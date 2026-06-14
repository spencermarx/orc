//! `orcd` — the daemon composition root.
//!
//! Wires the WS server ([`orc_api`]) to the tmux supervisor ([`orc_supervisor`]) by implementing the
//! [`AgentHost`] port, and boots from the environment. This is where effects meet the transport;
//! the engine stays a pure fold and `api` stays free of process/tmux deps.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};

use orc_api::{serve, AgentHost, LaunchRequest, RunningServer, ServeConfig};
use orc_protocol::domain::{
    arbitrate, AgentObservation, AgentRole, ObservationSource, PersonaRef, PromptAnswer, RunId,
};
use orc_store::Db;
use orc_supervisor::{
    adapter_for, harness_from_token, launch, normalize, observe_transcript_file, AdapterLaunch,
    AgentLaunch, AnswerOutcome, HarnessAdapter, TmuxServer, WriteQueue,
};

/// How long the write path waits for readiness / post-answer verification (a deadline, not a sleep).
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

/// A tmux-backed [`AgentHost`]: launches each harness's interactive CLI (or the `fake-agent`) into a
/// pane via its adapter, drives it, and observes it — the only place tmux/process effects live.
pub struct TmuxAgentHost {
    tmux: TmuxServer,
    agent_bin: PathBuf,
    /// The default worktree for un-orchestrated launches (a dispatched engineer's cwd is its bead's
    /// **recorded** worktree, carried on the launch request). `None` launches in the holder's cwd.
    workdir: Option<PathBuf>,
    /// The default personas directory (`personas/{role}.md`); a project's `.orc/` overrides it.
    /// `None` disables persona resolution (launches carry no addendum).
    personas_dir: Option<PathBuf>,
    /// Where per-run durable signals live: the `pipe-pane` raw log (`<run>.log`) opened at pane birth
    /// and the structured transcript (`<run>.jsonl`). `None` disables them (the holder-cwd case).
    transcripts_dir: Option<PathBuf>,
    /// The per-pane single-writer queue — the daemon and the human composer serialize on one PTY.
    writes: WriteQueue,
    /// Per-pane last-seen activity epoch (the watchdog), so `liveness` can tell new generic output
    /// (OutputDelta) from silence (Heartbeat) when no state signature matches.
    activity: Mutex<HashMap<String, u64>>,
}

impl TmuxAgentHost {
    pub fn new(tmux: TmuxServer, agent_bin: PathBuf) -> Self {
        Self {
            tmux,
            agent_bin,
            workdir: None,
            personas_dir: None,
            transcripts_dir: None,
            writes: WriteQueue::new(),
            activity: Mutex::new(HashMap::new()),
        }
    }

    /// Launch interactively in `workdir` (the agent's git worktree as cwd).
    pub fn with_workdir(mut self, workdir: Option<PathBuf>) -> Self {
        self.workdir = workdir;
        self
    }

    /// Set the default personas directory (`{personas_dir}/{stem}.md`; a project's `.orc/`
    /// overrides it per launch).
    pub fn with_personas_dir(mut self, dir: Option<PathBuf>) -> Self {
        self.personas_dir = dir;
        self
    }

    /// Resolve the **additive** persona text for a launch: the first existing candidate in the
    /// typed resolution order (`{project}/.orc/{stem}.md` > `{personas_dir}/{stem}.md` — the pure
    /// order lives in `orc_engine::personas`; the existence check + read happen here, at the edge).
    /// `None` launches with no addendum — the harness's own config still applies.
    fn resolve_persona(&self, persona: &PersonaRef, project_root: Option<&Path>) -> Option<String> {
        let dir = self.personas_dir.as_deref()?;
        orc_engine::personas::persona_candidates(project_root, dir, persona)
            .into_iter()
            .find(|p| p.is_file())
            .and_then(|p| std::fs::read_to_string(p).ok())
    }

    /// Set the directory for per-run durable signals (pipe-pane log + transcript JSONL).
    pub fn with_transcripts_dir(mut self, dir: Option<PathBuf>) -> Self {
        self.transcripts_dir = dir;
        self
    }

    /// Compose the launch system prompt: the resolved persona, plus — for a structured harness
    /// whose argv does **not** carry the signals-file path natively — the **signals-file addendum**
    /// naming the concrete path the persona's marker-emission clause targets (the spike-recorded
    /// mechanism: the agent appends its typed marker lines there; the supervisor observes them).
    fn compose_system_prompt(
        &self,
        adapter: &dyn HarnessAdapter,
        persona: Option<String>,
        transcript: Option<&Path>,
    ) -> Option<String> {
        let addendum = (adapter.observation_source()
            == orc_protocol::domain::ObservationSource::Structured
            && !adapter.transcript_in_argv())
        .then_some(transcript)
        .flatten()
        .map(|path| {
            format!(
                "## Signals file\nEmit each structured domain-signal marker your persona \
                 instructs (one JSON object per line, nothing else on the line) by appending to \
                 this exact file:\n{}\n",
                path.display()
            )
        });
        match (persona, addendum) {
            (Some(p), Some(a)) => Some(format!("{p}\n\n{a}")),
            (Some(p), None) => Some(p),
            (None, Some(a)) => Some(a),
            (None, None) => None,
        }
    }

    fn fake_bin(&self) -> String {
        self.agent_bin.to_string_lossy().into_owned()
    }

    fn transcript_path(&self, run: &str) -> Option<PathBuf> {
        self.transcripts_dir
            .as_ref()
            .map(|d| d.join(format!("{run}.jsonl")))
    }

    fn log_path(&self, run: &str) -> Option<PathBuf> {
        self.transcripts_dir
            .as_ref()
            .map(|d| d.join(format!("{run}.log")))
    }

    /// The structured transcript path for a pane (derived from its `@orc_run_id`), if configured.
    fn transcript_for_pane(&self, pane_id: &str) -> Option<PathBuf> {
        let run = self
            .tmux
            .get_pane_opt(pane_id, "@orc_run_id")
            .ok()
            .flatten()?;
        self.transcript_path(&run)
    }

    /// Resolve a pane's adapter from its durable `@orc_harness` identity cache.
    fn adapter_for_pane(&self, pane_id: &str) -> Result<orc_supervisor::Adapter> {
        let token = self
            .tmux
            .get_pane_opt(pane_id, "@orc_harness")?
            .ok_or_else(|| anyhow!("pane {pane_id} carries no @orc_harness"))?;
        let harness =
            harness_from_token(&token).ok_or_else(|| anyhow!("unknown harness token {token}"))?;
        Ok(adapter_for(harness, self.fake_bin()))
    }

    /// Build an interactive launch for a run via its harness adapter: the resolved **additive**
    /// persona, a minted session id where the harness supports one, the worktree as cwd, and the
    /// resolved launch knobs (yolo mapping + extra flags) from the project's config.
    #[allow(clippy::too_many_arguments)]
    fn interactive_launch(
        &self,
        run_id: RunId,
        role: AgentRole,
        adapter: &dyn HarnessAdapter,
        label: &str,
        transcript: Option<&Path>,
        cwd: Option<&Path>,
        persona: Option<&str>,
        knobs: &orc_api::LaunchKnobs,
    ) -> AgentLaunch {
        let session_id = adapter.fidelity().mints_session_id.then(mint_session_id);
        let spec = AdapterLaunch {
            worktree: cwd.or(self.workdir.as_deref()),
            persona,
            session_id: session_id.as_deref(),
            transcript,
            label,
            role,
            yolo: knobs.yolo,
            yolo_flags: &knobs.yolo_flags,
            agent_flags: &knobs.agent_flags,
        };
        AgentLaunch::interactive(adapter, run_id, role, &spec)
    }

    /// Open the durable `pipe-pane` log at pane birth, so output is never lost while the daemon is down.
    fn open_durable_log(&self, run: &str, pane_id: &str) -> Result<()> {
        if let Some(log) = self.log_path(run) {
            if let Some(parent) = log.parent() {
                std::fs::create_dir_all(parent).ok();
            }
            self.tmux.pipe_pane_to(pane_id, &log.to_string_lossy())?;
        }
        Ok(())
    }
}

impl AgentHost for TmuxAgentHost {
    fn launch(&self, req: &LaunchRequest) -> Result<String> {
        let adapter = adapter_for(req.harness, self.fake_bin());
        let transcript = self.transcript_path(&req.run_id);
        if let Some(t) = &transcript {
            if let Some(parent) = t.parent() {
                std::fs::create_dir_all(parent).ok();
            }
        }
        // The deployed control-plane requirement, wired: resolve the typed persona selector and
        // inject it additively (where the harness supports a system-prompt flag), composed with
        // the signals-file addendum where the argv does not carry the path natively.
        let persona = self.resolve_persona(&req.persona, req.project_root.as_deref());
        let prompt = self.compose_system_prompt(&adapter, persona, transcript.as_deref());
        let spec = self.interactive_launch(
            RunId::new(&req.run_id),
            req.role,
            &adapter,
            &req.label,
            transcript.as_deref(),
            req.cwd.as_deref(),
            prompt.as_deref(),
            &req.knobs,
        );
        let pane = launch(&self.tmux, &spec)?;
        self.open_durable_log(&req.run_id, &pane)?;
        Ok(pane)
    }

    fn observe(&self, pane_id: &str) -> Result<Option<AgentObservation>> {
        // A `remain-on-exit` death is the most authoritative fact — a crash is never mistaken for live.
        if self.tmux.pane_is_dead(pane_id)? {
            let status = self.tmux.pane_dead_status(pane_id)?;
            return Ok(Some(AgentObservation::Exited { status }));
        }
        let adapter = self.adapter_for_pane(pane_id)?;
        // Inverted observation: where the harness emits structured signals, the transcript is the
        // substrate; capture is the fallback. Structured wins on conflict (`arbitrate`); the frame is
        // normalized so spinner/counter churn never flaps the state.
        let structured = if adapter.observation_source() == ObservationSource::Structured {
            self.transcript_for_pane(pane_id)
                .as_deref()
                .and_then(observe_transcript_file)
        } else {
            None
        };
        let frame = self.tmux.capture_pane(pane_id)?;
        let capture = adapter.classify_capture(&normalize(&frame));
        Ok(arbitrate(structured, capture))
    }

    fn liveness(&self, pane_id: &str) -> Result<orc_protocol::domain::LivenessFact> {
        use orc_protocol::domain::LivenessFact;
        // The supervisor's whole health vocabulary is raw facts — it never names a domain-health
        // state. A recognized observation maps straight to its fact; otherwise the activity watchdog
        // distinguishes new generic output (OutputDelta) from silence (Heartbeat).
        if let Some(obs) = self.observe(pane_id)? {
            return Ok(orc_supervisor::fact_for(&obs));
        }
        let act = self.tmux.window_activity(pane_id).unwrap_or(0);
        let advanced = {
            let mut seen = self.activity.lock().unwrap();
            let prev = seen.insert(pane_id.to_string(), act);
            prev.map(|p| act > p).unwrap_or(true)
        };
        Ok(if advanced {
            LivenessFact::OutputDelta
        } else {
            LivenessFact::Heartbeat
        })
    }

    fn domain_signals(&self, pane_id: &str) -> Result<Vec<orc_protocol::domain::DomainSignal>> {
        // The domain channel rides the same structured substrate as liveness but is classified
        // separately — ONE observer over the ONE `DomainSignal` union (worker signals + reviewer
        // verdicts), returned as the full ordered marker stream (the api consumes it behind a
        // cursor). A capture-fallback harness has no structured channel → no signals (fail-safe to
        // a human via the liveness path); a domain signal/verdict is never scraped from the screen.
        let adapter = self.adapter_for_pane(pane_id)?;
        if adapter.observation_source() != ObservationSource::Structured {
            return Ok(Vec::new());
        }
        Ok(self
            .transcript_for_pane(pane_id)
            .as_deref()
            .map(orc_supervisor::observe_domain_signals_file)
            .unwrap_or_default())
    }

    fn costs(&self, pane_id: &str) -> Result<Vec<orc_protocol::domain::CostFigure>> {
        // 3c — cost rides the **same** transcript substrate, classified off the `usage` field; only a
        // harness whose `cost_source()` is `Transcript` carries it (else the run's cost is honestly
        // `Unavailable`). Cost never opens a second harness reader (harness-agnosticism holds).
        let adapter = self.adapter_for_pane(pane_id)?;
        if adapter.cost_source() != orc_supervisor::CostSource::Transcript {
            return Ok(Vec::new());
        }
        Ok(self
            .transcript_for_pane(pane_id)
            .as_deref()
            .map(orc_supervisor::observe_costs_file)
            .unwrap_or_default())
    }

    fn capture(&self, pane_id: &str) -> Result<String> {
        self.tmux.capture_pane(pane_id)
    }

    fn is_alive(&self, pane_id: &str) -> Result<bool> {
        Ok(!self.tmux.pane_is_dead(pane_id)?)
    }

    fn send_prompt(&self, pane_id: &str, text: &str) -> Result<()> {
        // Disciplined delivery: serialize on the pane's single-writer queue, gate on **affirmative**
        // readiness — the pane classifies as settled (turn complete) or awaiting input — then
        // named-buffer bracketed paste + separate submit. A just-spawned pane that has not yet drawn
        // its prompt is mid-startup, NOT ready: a paste landing before the CLI's alt-screen init
        // would be wiped/unread (and `Exited` never matches, so a dead pane fails loudly).
        let adapter = self.adapter_for_pane(pane_id)?;
        let submit = adapter.submit_key();
        let ready = || {
            matches!(
                self.observe(pane_id).ok().flatten(),
                Some(AgentObservation::TurnComplete) | Some(AgentObservation::AwaitingInput { .. })
            )
        };
        self.writes
            .deliver(&self.tmux, pane_id, text, submit, ready, WRITE_TIMEOUT)
    }

    fn answer_prompt(&self, pane_id: &str, answer: &PromptAnswer) -> Result<()> {
        // The prompt kind is observed from the pane; the answer is mapped via the harness's recorded
        // grammar, verified after the fact, and fails safe to a human for anything uncovered.
        let adapter = self.adapter_for_pane(pane_id)?;
        let kind = match self
            .observe(pane_id)?
            .ok_or_else(|| anyhow!("no observation"))?
        {
            AgentObservation::AwaitingInput { kind } => kind,
            other => anyhow::bail!("answer_prompt: pane is not awaiting input ({other:?})"),
        };
        match orc_supervisor::answer_prompt(
            &self.tmux,
            &adapter,
            pane_id,
            kind,
            answer,
            WRITE_TIMEOUT,
        )? {
            AnswerOutcome::Verified => Ok(()),
            AnswerOutcome::Unverified => Err(anyhow!(
                "answer sent but not verified against the pane state"
            )),
            AnswerOutcome::FailSafe => Err(anyhow!(
                "prompt outside the recorded grammar — failed safe to a human (no key pressed)"
            )),
        }
    }

    fn respawn(&self, pane_id: &str, knobs: &orc_api::LaunchKnobs) -> Result<String> {
        // Preserve identity + worktree: read them from the old pane's cache/cwd, kill it, and relaunch
        // the same run in the same worktree via its adapter.
        let info = self
            .tmux
            .pane_info(pane_id)?
            .ok_or_else(|| anyhow!("respawn: pane {pane_id} not found"))?;
        let run = info
            .run_id
            .clone()
            .ok_or_else(|| anyhow!("respawn: pane has no run id"))?;
        let role = info
            .role
            .as_deref()
            .and_then(AgentRole::from_label)
            .ok_or_else(|| anyhow!("respawn: pane has no valid role"))?;
        let cwd = self.tmux.pane_current_path(pane_id).ok().map(PathBuf::from);
        let adapter = self.adapter_for_pane(pane_id)?;

        self.tmux.kill_pane(pane_id)?;
        let session_id = adapter.fidelity().mints_session_id.then(mint_session_id);
        let transcript = self.transcript_path(&run);
        // Re-resolve the role persona for the respawned run; the preserved worktree doubles as the
        // project root for the `.orc/` override (a worktree checkout carries the project's `.orc/`).
        let persona = self.resolve_persona(&PersonaRef::Role(role), cwd.as_deref());
        let prompt = self.compose_system_prompt(&adapter, persona, transcript.as_deref());
        let spec = AdapterLaunch {
            worktree: cwd.as_deref().or(self.workdir.as_deref()),
            persona: prompt.as_deref(),
            session_id: session_id.as_deref(),
            transcript: transcript.as_deref(),
            label: "respawn",
            role,
            // The respawned run keeps its project's resolved knobs (a yolo agent that suddenly
            // prompted for permissions would hang — zero-problematic-state).
            yolo: knobs.yolo,
            yolo_flags: &knobs.yolo_flags,
            agent_flags: &knobs.agent_flags,
        };
        let relaunch = AgentLaunch::interactive(&adapter, RunId::new(run.clone()), role, &spec);
        let pane = launch(&self.tmux, &relaunch)?;
        // Reopen the durable log so the respawned agent's output is captured too.
        self.open_durable_log(&run, &pane)?;
        Ok(pane)
    }

    fn reap(&self, pane_id: &str) -> Result<()> {
        orc_supervisor::teardown(&self.tmux, pane_id)
    }

    fn reconcile(&self) -> Result<Vec<orc_api::ReconciledAgent>> {
        // The daemon owns its private tmux server: ensure it is up (idempotent — a no-op on restart,
        // where the holder + live agent panes already exist) before sweeping the fleet. Liveness is
        // rebuilt from durable pane metadata (the `@orc_*` cache + dead flag), never a fresh capture.
        self.tmux.ensure_started()?;
        Ok(self
            .tmux
            .agent_panes()?
            .into_iter()
            .filter_map(|p| {
                p.run_id.map(|run| orc_api::ReconciledAgent {
                    run,
                    pane: p.pane_id,
                    dead: p.dead,
                })
            })
            .collect())
    }
}

/// Mint a fresh session id in UUID shape (the form `claude --session-id` expects), derived from a
/// time-ordered ULID so it is unique without an extra dependency.
fn mint_session_id() -> String {
    let b = ulid::Ulid::new().to_bytes();
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

/// Daemon configuration, resolved from the environment.
#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub port: u16,
    pub token: String,
    pub tmux_socket: String,
    pub agent_bin: PathBuf,
    pub db_path: PathBuf,
    /// The default personas directory (`ORC_PERSONAS_DIR`, default `personas/`).
    pub personas_dir: PathBuf,
    /// The root/global config tier directory (`ORC_CONFIG_DIR`; its `config` file is the outermost
    /// tier of the three-tier resolution). `None` = no root tier.
    pub config_root: Option<PathBuf>,
}

impl DaemonConfig {
    pub fn from_env() -> Self {
        let env = |k: &str| std::env::var(k).ok();
        DaemonConfig {
            port: env("ORC_PORT").and_then(|s| s.parse().ok()).unwrap_or(8787),
            token: env("ORC_TOKEN").unwrap_or_else(|| "dev-token".into()),
            tmux_socket: env("ORC_TMUX_SOCKET").unwrap_or_else(|| "orc".into()),
            agent_bin: env("ORC_FAKE_AGENT_BIN")
                .map(PathBuf::from)
                .unwrap_or_else(|| "fake-agent".into()),
            db_path: env("ORC_DB_PATH")
                .map(PathBuf::from)
                .unwrap_or_else(|| ".orc-runtime/orc.sqlite".into()),
            personas_dir: env("ORC_PERSONAS_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| "personas".into()),
            config_root: env("ORC_CONFIG_DIR").map(PathBuf::from),
        }
    }
}

/// Boot the daemon from the given configuration: open the store (migrate), build the tmux host, and
/// serve. Returns the running server (which keeps the agent fleet alive independent of any UI).
pub async fn run(config: DaemonConfig) -> Result<RunningServer> {
    if let Some(parent) = config.db_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).context("create db dir")?;
        }
    }
    let db = Db::open(&config.db_path).context("open store")?;
    let host = TmuxAgentHost::new(
        TmuxServer::with_socket(config.tmux_socket),
        config.agent_bin,
    )
    .with_personas_dir(Some(config.personas_dir));
    serve(
        ServeConfig {
            token: config.token,
            db,
            version: env!("CARGO_PKG_VERSION").into(),
            // The root/global tier of every project's three-tier `.orc/config` resolution.
            config_root: config.config_root,
        },
        host,
        config.port,
    )
    .await
}

/// Boot from environment variables (`ORC_PORT`, `ORC_TOKEN`, `ORC_TMUX_SOCKET`,
/// `ORC_FAKE_AGENT_BIN`, `ORC_DB_PATH`, `ORC_PERSONAS_DIR`, `ORC_CONFIG_DIR`).
pub async fn run_from_env() -> Result<RunningServer> {
    run(DaemonConfig::from_env()).await
}
