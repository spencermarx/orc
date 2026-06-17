//! The WS/HTTP server (§6.2/§6.3), now backed by the **durable activity log** (Phase 2).
//!
//! Effects are injected through the [`AgentHost`] port, so this crate stays free of tmux/git/process
//! deps (the `orcd` composition root supplies a tmux-backed host) — preserving the one-way dependency
//! graph (`api → store → engine`). The server boots (reconcile against the live fleet), binds
//! `127.0.0.1`, runs the auth handshake, and applies commands through the **transactional command
//! seam** in `orc-store`: the in-memory `TopicLog`/`IdempotencyRegistry` are gone (direct cutover) —
//! the durable `activity_log` is the source of sequence + history, and idempotency is a committed
//! table. Domain events stream on `Topic::Fleet` (durable, resumable); agent terminal output streams
//! on `Topic::AgentStream` (ephemeral — terminal bytes never enter the durable store).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Query as AxumQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::{oneshot, Mutex};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use orc_engine::{
    fold, EngineCommand, EngineEvent, EngineState, FleetState, Gate, GitOp, HealthPolicy, Hook,
    Hydration, OrchestrationConfig,
};
use orc_protocol::domain::{
    AgentCommand, AgentObservation, AgentRole, AutoResolveTrigger, BeadId, CommandKind,
    ConditionCause, ConditionKind, CorrelationId, CostFigure, CostRollup, DomainSignal,
    EntityCommand, EntityRef, EventKind, GateKind, GateMode, GoalId, GoalResult, Harness,
    IdempotencyKey, LifecyclePhase, LivenessFact, PersonaRef, Plan, PlanMode, ProjectConfigView,
    ProjectId, PromptAnswer, RosterEntry, RunId, RunState, TerminalBytes, WorkerSignal,
};
use orc_protocol::wire::{
    ClientMessage, Command, CommandOutcome, CommandResult, Delta, QueryKind, QueryResult,
    QueryResultKind, Seq, ServerMessage, Snapshot, Subscribe, Topic, WireError,
};
use orc_store::{AppendedEvent, Db, RunBinding, WorkTracking, SYSTEM_PROJECT_ID};

use crate::auth::{bind_addr, AuthConfig};
use crate::hub::Hub;

/// What an agent run is launched as — **the launch carrier** of the one launch path. The harness/
/// role flow into the spawn; the run **inhabits** an entity, persisted as the run→entity binding at
/// spawn. The typed persona selector + the project root feed the host's additive persona resolution;
/// the cwd is the bead's **recorded** worktree once provisioned; the knobs are the carrier
/// config-resolution seeds later (defined here, filled by nothing yet). The session id is resolved
/// host-side at launch.
pub struct LaunchRequest {
    pub run_id: String,
    pub harness: orc_protocol::domain::Harness,
    pub role: orc_protocol::domain::AgentRole,
    pub label: String,
    /// The typed persona selector (role-resolved default; `Named` is 3b's seam) — resolved
    /// `{project}/.orc/{stem}.md` > `{personas}/{stem}.md` and injected **additively** by the host.
    pub persona: PersonaRef,
    /// The run's working directory — the bead's recorded worktree when provisioned; `None` falls
    /// back to the host's default workdir.
    pub cwd: Option<PathBuf>,
    /// The project root the persona override resolves under, when known.
    pub project_root: Option<PathBuf>,
    /// The launch knobs (yolo/agent flags, template) — seeded later by config-resolution.
    pub knobs: LaunchKnobs,
}

/// The launch knobs the carrier accepts — seeded per launch from the project's resolved
/// `LaunchConfig` slice (the config loader's output).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchKnobs {
    /// Auto-approve permissioned actions (the yolo flag family) — mapped per harness by the adapter.
    pub yolo: bool,
    /// Custom auto-accept flags overriding the adapter's per-harness yolo default (v1 `yolo_flags`).
    pub yolo_flags: Vec<String>,
    /// Extra harness CLI flags (the adapter validates them against the interactive invariant).
    pub agent_flags: Vec<String>,
    /// A named launch template.
    pub template: Option<String>,
}

/// One agent re-discovered by the boot reconcile sweep — its run id, its tmux pane, and whether the
/// process is dead (rebuilt from durable pane metadata, never from a fresh capture).
pub struct ReconciledAgent {
    pub run: String,
    pub pane: String,
    pub dead: bool,
}

/// The effect port: launching agents, driving them, and observing their panes. Implemented by the
/// composition root (`orcd`) over the tmux supervisor; mockable in tests.
pub trait AgentHost: Send + Sync + 'static {
    /// Launch an agent run interactively, returning its tmux pane id.
    fn launch(&self, req: &LaunchRequest) -> Result<String>;
    /// One-step typed observation of a pane.
    fn observe(&self, pane_id: &str) -> Result<Option<AgentObservation>>;
    /// The raw [`LivenessFact`] for a pane — the only health signal the api feeds the engine.
    fn liveness(&self, pane_id: &str) -> Result<LivenessFact>;
    /// The **ordered stream** of structured domain signals observed from a pane — the one typed
    /// union (worker signals + reviewer verdicts), distinct from liveness (it carries the agent's
    /// *asserted intent*, fed to the orchestration fold behind a per-run consumption cursor so a
    /// repeated identical signal — `NeedsReview` re-signalled after feedback — still folds). Empty
    /// for a harness with no structured channel — a domain signal/verdict is never fabricated from
    /// a screen scrape.
    fn domain_signals(&self, pane_id: &str) -> Result<Vec<DomainSignal>>;
    /// The **ordered per-turn cost figures** observed from the harness's structured substrate (3c) —
    /// classified off the **same** transcript liveness reads (cost never opens a *second* harness
    /// reader). Empty for a harness whose `cost_source()` is not `Transcript`, so the run's cost is
    /// honestly `Unavailable` — never a fabricated `$0`. The api ingests these into the cost context
    /// behind the per-turn idempotency key.
    fn costs(&self, pane_id: &str) -> Result<Vec<orc_protocol::domain::CostFigure>>;
    /// Capture a pane's current visible content (the classification/signature-matching source —
    /// `classify_capture` needs the normalized rendered frame, independent of the byte stream).
    fn capture(&self, pane_id: &str) -> Result<String>;
    /// Incrementally tail a run's durable raw `pipe-pane <run>.log` from byte offset `from`, returning
    /// the new bytes (SGR/CSI intact) and the advanced offset. The **supervisor effect** behind the
    /// raw terminal stream (BF-4): the api owns no fs/tmux reads. `run` is the run id (the log is keyed
    /// by run, not pane). Returns `(vec![], from)` when there is nothing new.
    fn read_output_tail(&self, run: &str, from: u64) -> Result<(Vec<u8>, u64)>;
    /// Whether the pane's process is still alive.
    fn is_alive(&self, pane_id: &str) -> Result<bool>;
    /// Deliver a prompt to a running agent (readiness-gated; the supervisor owns the write path).
    fn send_prompt(&self, pane_id: &str, text: &str) -> Result<()>;
    /// Answer a running agent's permission/question prompt with a typed answer.
    fn answer_prompt(&self, pane_id: &str, answer: &PromptAnswer) -> Result<()>;
    /// Auto-respawn a stalled agent **in its existing worktree** (an engine effect), keeping its
    /// project's resolved launch knobs: returns the new pane id.
    fn respawn(&self, pane_id: &str, knobs: &LaunchKnobs) -> Result<String>;
    /// Reap a running agent (the terminal effect of a user `Halt`): tear its pane down.
    fn reap(&self, pane_id: &str) -> Result<()>;
    /// Every agent pane currently in the fleet, rebuilt from durable pane metadata — the boot reconcile.
    fn reconcile(&self) -> Result<Vec<ReconciledAgent>>;
}

/// Server configuration.
pub struct ServeConfig {
    pub token: String,
    pub db: Db,
    pub version: String,
    /// The **root/global config tier** directory (its `config` file is the outermost tier of the
    /// three-tier resolution: `{project}/.orc/config` > `{project}/.orc/config.local` > here).
    /// `None` = no root tier (the documented defaults apply where the project tiers are silent).
    pub config_root: Option<PathBuf>,
    /// The engine `HealthPolicy` resolved at boot (BF-5) — the production default (15 min / 30 min /
    /// 3) unless `ORC_HEALTH_STALL_MS`/`ORC_HEALTH_RESTART_MS`/`ORC_HEALTH_MAX_RESPAWNS` override it,
    /// so an e2e daemon can run a fast stall→respawn policy in wall-clock.
    pub health_policy: HealthPolicy,
}

struct Inner {
    db: Db,
    /// The engine fold's state — fleet health + the orchestration brain (one state, one fold).
    engine: EngineState,
    /// The run → tmux pane id registry.
    panes: HashMap<RunId, String>,
    hub: Hub,
    /// Ephemeral per-run output sequence (terminal bytes are never persisted; output resume is the
    /// Phase-1 `pipe-pane` log, not the durable activity log).
    output_seq: HashMap<RunId, u32>,
    /// The per-run byte offset into the durable `pipe-pane <run>.log` the raw-terminal tail has read
    /// up to (BF-4). Advances only to the last valid UTF-8 boundary; resets on pane (re)birth.
    output_offset: HashMap<RunId, u64>,
    /// The per-run partial-UTF-8 **carry buffer** — bytes after the last valid UTF-8 boundary of the
    /// previous read, prepended to the next read so a multibyte glyph straddling a tail boundary is
    /// never mangled and no byte is dropped or duplicated.
    output_carry: HashMap<RunId, Vec<u8>>,
    /// The root/global config tier directory (the outermost tier of every project's resolution).
    config_root: Option<PathBuf>,
    /// Each project's resolved **launch slice** (seeded with the rest of its config; read at every
    /// launch to fill the carrier's `LaunchKnobs`).
    launch_configs: HashMap<ProjectId, crate::config::LaunchConfig>,
    /// Each project's resolved **board roster** (3b) — read when the fold emits `LaunchRoster` to
    /// expand the co-planning board. Empty/unconfigured → the edge applies the default five.
    rosters: HashMap<ProjectId, Vec<crate::config::BoardMember>>,
    /// Each project's resolved **budget slice** (3c) — read by the cost-ingest evaluation to govern
    /// spend against the per-project + workspace caps. Default (uncapped) until config resolution.
    budgets: HashMap<ProjectId, orc_protocol::domain::BudgetConfig>,
    /// Each project's resolved **orchestration slice** — retained (not just handed to the fold) so the
    /// read-only `ProjectConfig{project}` query can surface posture/gates/caps/rounds to the §28
    /// settings surface. Editing stays a Phase-5 Settings + config-write concern.
    orch_configs: HashMap<ProjectId, OrchestrationConfig>,
    /// The last wall-clock ms a `CostUpdated` delta was emitted **per project** — the bounded ~10s
    /// cost-meter cadence (never per-token; a contained ingest moves the project meter at most once per
    /// window).
    last_cost_emit_ms: HashMap<ProjectId, u64>,
    /// Each project's resolved **routed-hooks slice** — the opaque NL hooks with no fold reader,
    /// routed verbatim by their edge consumer (`bead_creation` → the Captain's synthesis brief at
    /// board launch). Seeded with the rest of its config so the slice is never resolved-and-discarded.
    hooks: HashMap<ProjectId, crate::config::RoutedHooks>,
}

struct AppState<H: AgentHost> {
    auth: AuthConfig,
    host: H,
    version: String,
    inner: Mutex<Inner>,
}

/// A running server handle; `shutdown` stops it gracefully.
pub struct RunningServer {
    pub addr: SocketAddr,
    shutdown: oneshot::Sender<()>,
    join: JoinHandle<()>,
    /// Cancels the low-frequency budget re-evaluation watchdog at shutdown.
    watchdog: CancellationToken,
}

impl RunningServer {
    /// The `ws://` URL for a client to connect with a token.
    pub fn ws_url(&self, token: &str) -> String {
        format!("ws://{}/ws?token={}", self.addr, token)
    }

    pub async fn shutdown(self) {
        self.watchdog.cancel();
        let _ = self.shutdown.send(());
        let _ = self.join.await;
    }
}

/// Boot the daemon and bind `127.0.0.1:port` (0 = ephemeral), then serve until shut down. The boot
/// sequence is: migrate + integrity-check + rebuild-read (in `Db::open`) → **reconcile** against the
/// live tmux fleet → **resume** observation of every re-discovered agent exactly once → **replay** any
/// pending write-intents.
pub async fn serve<H: AgentHost>(config: ServeConfig, host: H, port: u16) -> Result<RunningServer> {
    let reconciled = host.reconcile()?;
    let mut panes = HashMap::new();
    let mut runs = Vec::new();
    for agent in &reconciled {
        let run = RunId::new(&agent.run);
        panes.insert(run.clone(), agent.pane.clone());
        runs.push((
            run,
            if agent.dead {
                RunState::Dead
            } else {
                RunState::Working
            },
        ));
    }
    let engine = EngineState::new(
        // BF-5: seed the fold with the boot-resolved HealthPolicy (production default unless the
        // ORC_HEALTH_* env overrides set a faster one) instead of the hard-coded Default.
        FleetState::reconciled_with_policy(runs, config.health_policy),
        orc_engine::OrchestrationState::default(),
    );

    let state = Arc::new(AppState {
        auth: AuthConfig::new(config.token),
        host,
        version: config.version,
        inner: Mutex::new(Inner {
            db: config.db,
            engine,
            panes,
            hub: Hub::new(),
            output_seq: HashMap::new(),
            output_offset: HashMap::new(),
            output_carry: HashMap::new(),
            config_root: config.config_root,
            launch_configs: HashMap::new(),
            rosters: HashMap::new(),
            budgets: HashMap::new(),
            orch_configs: HashMap::new(),
            last_cost_emit_ms: HashMap::new(),
            hooks: HashMap::new(),
        }),
    });

    // The boot slot (orchestration-continuity): migrate + integrity + rebuild-read ran in `Db::open`;
    // now reconcile merge intents (so hydrate reads a correct `merged_sha`), seed each project's
    // re-resolved config, **hydrate the orchestration state + reconcile it with the live fleet**, and
    // only THEN resume supervision/signal consumption and fire one `EvaluateReady` per project.
    // Nothing consumes an agent signal before the fold can receive it (the deployed bug: a boot
    // transcript re-read claimed a verdict and dropped it into the empty default fold).
    reconcile_merges_at_boot(&state).await;
    seed_project_configs_at_boot(&state).await;
    hydrate_orchestration_at_boot(&state, &reconciled).await;
    resume_after_boot(&state, &reconciled).await;
    evaluate_ready_at_boot(&state).await;

    // The low-frequency budget re-evaluation watchdog: a month roll (or a raised cap) un-pauses an
    // idle fleet with no new spend (3c). Spawned with a clone of the state Arc before the router
    // consumes it; cancelled at shutdown.
    let watchdog = CancellationToken::new();
    tokio::spawn(budget_watchdog(state.clone(), watchdog.clone()));

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/ws", get(ws_handler::<H>))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(bind_addr(port)).await?;
    let addr = listener.local_addr()?;
    let (shutdown, rx) = oneshot::channel();
    let join = tokio::spawn(async move {
        let svc = app.into_make_service_with_connect_info::<SocketAddr>();
        let _ = axum::serve(listener, svc)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await;
    });
    Ok(RunningServer {
        addr,
        shutdown,
        join,
        watchdog,
    })
}

/// The budget re-evaluation **watchdog** — the production cadence for [`reevaluate_budgets`]: a
/// low-frequency wall-clock tick (no new runtime primitive — the same `tokio::time::interval` the
/// per-pane supervisor uses) that sweeps open budget escalations so a **month roll or a raised cap
/// un-pauses an idle fleet** without waiting for the next spend event. The re-evaluation *logic* is
/// the directly-callable `reevaluate_budgets` (tests drive it under a `FixedClock`); this is only the
/// timer. Runs until the server cancels it at shutdown.
async fn budget_watchdog<H: AgentHost>(state: Arc<AppState<H>>, cancel: CancellationToken) {
    let mut ticker = tokio::time::interval(Duration::from_secs(30));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            _ = ticker.tick() => {
                let mut inner = state.inner.lock().await;
                let now_ms = inner.db.clock_now_ms().max(0) as u64;
                reevaluate_budgets(&state, &mut inner, now_ms);
            }
        }
    }
}

/// The boot **reconcile** of the cross-system merge journal: for every real project (the typed
/// class discriminant — the system project has no repo), complete or roll forward any `merging`
/// intent interrupted by a crash, so the read model never diverges from git.
async fn reconcile_merges_at_boot<H: AgentHost>(state: &Arc<AppState<H>>) {
    let mut inner = state.inner.lock().await;
    let projects = inner.db.projects().unwrap_or_default();
    for project in projects {
        if let Ok(Some(loc)) = inner.db.project_git(&project.id) {
            let git = orc_store::GitTopology::open(&loc.repo_path);
            let _ = orc_store::reconcile_merges(&mut inner.db, &git);
        }
    }
}

/// Seed every real project's resolved config at **daemon boot** (the second of the two standing
/// seed points; the first is project creation). Replay-safe by construction: each boot's
/// `ProjectConfigResolved` follows the project's creation in the total order.
async fn seed_project_configs_at_boot<H: AgentHost>(state: &Arc<AppState<H>>) {
    let mut inner = state.inner.lock().await;
    let projects = inner.db.projects().unwrap_or_default();
    for project in projects {
        resolve_project_config(&mut inner, &project.id);
    }
}

/// **Hydrate the orchestration state + reconcile it with the live fleet** — the rebuild, in the boot
/// slot *after* config seeding and *before* supervision resumes. Hydration reconstructs the fold's
/// read model from the **durable system of record** (the authoritative columns + open conditions +
/// withheld gates + M2's goal-review round) — never by replaying the activity log through the live
/// fold (replay re-emits effects). Then the fleet reconcile restores each live run's in-flight
/// posture (a second worker is never launched onto live work) and surfaces crash windows.
async fn hydrate_orchestration_at_boot<H: AgentHost>(
    state: &Arc<AppState<H>>,
    reconciled: &[ReconciledAgent],
) {
    let mut inner = state.inner.lock().await;
    let inner = &mut *inner;

    // ── Hydrate the read model from the durable record (data at the edge; the fold stays pure). ──
    match inner.db.hydrate_orchestration() {
        Ok(mut h) => {
            // 3b — the co-planning plan is durable only in `plan.json` on disk (not a store column).
            // For any goal whose withheld `GateKind::Plan` survived the restart, read the file into
            // its `HydratedGoal` so the durable gate and the fold version agree and a pre-restart
            // `Approve{version}` still decomposes — without re-deliberating the board.
            restore_withheld_plans(inner, &mut h);
            inner.engine.orch.hydrate(h);
        }
        Err(e) => {
            tracing::error!(error = %e, "orchestration hydration failed — booting on the live fleet only");
        }
    }

    // ── Fleet reconcile: a live run bound to an entity restores that entity's in-flight posture, so
    // a second worker is never launched onto work a live worker already inhabits. ──
    for agent in reconciled {
        if agent.dead {
            continue;
        }
        let run = RunId::new(&agent.run);
        let Ok(Some(binding)) = inner.db.run_binding(&run) else {
            continue; // an unbound fleet run (e.g. the holder) — nothing to restore
        };
        reconcile_live_run(state, inner, &run, &binding);
    }

    // ── Crash window: a reviewer verdict claimed (durably) but whose outcome never committed — the
    // bead is still Reviewing with no merge intent and no escalation. Surface it (never drop it). ──
    for (run, project, on) in inner.db.orphaned_reviewer_verdicts().unwrap_or_default() {
        tracing::warn!(run = %run, ?on, "reviewer verdict claimed but outcome absent — escalating");
        let key = fresh_key();
        let _ = apply_entity(
            state,
            inner,
            &key,
            &EntityCommand::EmitCondition {
                project: project.clone(),
                kind: ConditionKind::Escalation,
                on: on.clone(),
                detail: Some(
                    "reviewer verdict was claimed but its outcome was lost to a crash".into(),
                ),
                cause: None,
            },
            Some(&project),
            0,
        );
    }
}

/// Fill `HydratedGoal.plan`/`plan_version` from the on-disk `plan.json` for any goal whose withheld
/// `GateKind::Plan` survived the restart (3b) — the plan VALUE lives in the file, not a store column,
/// so the durable gate and the fold version reconcile here, at the edge, before `hydrate()` consumes
/// the data. Goals without a withheld Plan gate keep `None`/0 and re-deliberate on Plan re-entry.
fn restore_withheld_plans(inner: &Inner, h: &mut Hydration) {
    use std::collections::HashSet;
    let planned: HashSet<GoalId> = h
        .gates
        .iter()
        .filter(|(_, k, _)| *k == GateKind::Plan)
        .filter_map(|(_, _, e)| match e {
            EntityRef::Goal(g) => Some(g.clone()),
            _ => None,
        })
        .collect();
    if planned.is_empty() {
        return;
    }
    for hg in h.goals.iter_mut() {
        if planned.contains(&hg.id) {
            if let Some((plan, version)) = read_goal_plan(inner, &hg.id) {
                hg.plan = Some(plan);
                hg.plan_version = version;
            }
        }
    }
}

/// Read + parse a goal's durable `plan.json`, returning the plan and its version (the durable home of
/// the plan version is the file itself).
fn read_goal_plan(inner: &Inner, goal: &GoalId) -> Option<(Plan, u32)> {
    let path = goal_plan_dir(inner, goal)?.join("plan.json");
    let plan: Plan = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let version = plan.version;
    Some((plan, version))
}

/// Restore one live run's in-flight posture from its durable binding (the role tells engineer from
/// conflict-resolver/reviewer/captain). The engineer path also completes a `BeadAssigned` lost to
/// the spawn/assign two-transaction crash window and re-provisions a dispatched-but-unprovisioned
/// bead — so the bead is dispatched/assigned BEFORE any `EvaluateReady` (no double-launch).
fn reconcile_live_run<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    run: &RunId,
    binding: &RunBinding,
) {
    match (binding.role, &binding.entity) {
        (Some(AgentRole::Engineer), EntityRef::Bead(bead)) => {
            let project = inner
                .db
                .entity_project(&binding.entity)
                .ok()
                .flatten()
                .unwrap_or_else(system_project);
            // Re-provision a dispatched-but-unprovisioned bead (NULL provision identity) — the git
            // primitives tolerate re-entry; nothing else reads the worktree until this records it.
            if inner.db.bead_provision(bead).ok().flatten().is_none() {
                if let Some(goal) = inner.engine.orch.bead_goal(bead) {
                    apply_git(
                        state,
                        inner,
                        GitOp::CreateBeadWorktree {
                            project: project.clone(),
                            goal,
                            bead: bead.clone(),
                        },
                        0,
                    );
                }
            }
            // Complete the assignment if it was lost to the crash window (assignee NULL or stale): a
            // live engineer's bead is dispatched/assigned, and its brief (which rides `BeadAssigned`)
            // is delivered — it was never sent if the assign transaction never committed.
            if inner.engine.orch.bead_assignee(bead).as_ref() != Some(run) {
                let key = fresh_key();
                let _ = apply_entity(
                    state,
                    inner,
                    &key,
                    &EntityCommand::AssignBead {
                        project: project.clone(),
                        bead: bead.clone(),
                        run: Some(run.clone()),
                    },
                    Some(&project),
                    0,
                );
            }
        }
        (Some(AgentRole::ConflictResolver), EntityRef::Bead(bead)) => {
            // Pure fold-local state (set in merge_outcome) — rebuilt from the live resolver's role.
            inner.engine.orch.set_resolving_conflict(bead);
        }
        (Some(AgentRole::Captain), EntityRef::Goal(goal)) => {
            inner.engine.orch.set_goal_run(goal, run.clone());
        }
        (Some(AgentRole::BoardMember), EntityRef::Goal(_)) => {
            // 3b — board deliberation state is NOT persisted (continuity's contract): a restart
            // **reaps** the live board members (no orphans, no posture restored — unlike a reviewer
            // they hold no durable verdict) and, because the goal is durably `phase=Plan`, re-enters
            // the board loop (a fresh `LaunchRoster` rebuilds the count from 0).
            if let Some(pane) = inner.panes.get(run).cloned() {
                let _ = state.host.reap(&pane);
            }
            inner.panes.remove(run);
        }
        // A live reviewer is mid-review: the bead/goal stays Reviewing/Review and its verdict folds
        // when it arrives (the durable one-verdict-per-run claim absorbs a transcript re-read). A
        // Scout carries no orchestration posture. A NULL role (pre-v6 binding) is left conservative —
        // nothing fabricated.
        _ => {}
    }
}

/// One explicit `EvaluateReady` per project at the end of the boot slot — resumes the dispatch wave
/// AFTER the fold is hydrated + the fleet reconciled (so a live bound bead is never re-launched).
async fn evaluate_ready_at_boot<H: AgentHost>(state: &Arc<AppState<H>>) {
    let mut inner = state.inner.lock().await;
    let inner = &mut *inner;
    let projects: Vec<ProjectId> = inner
        .db
        .projects()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.id)
        .collect();
    for project in projects {
        // Run the deployed ready query (the engine never re-implements it) and feed the result back
        // through the fold — the same path `EngineCommand::EvaluateReady` takes, fired once per
        // project now that the fold is hydrated + the fleet reconciled.
        let beads: Vec<BeadId> = inner
            .db
            .ready(&project)
            .map(|r| r.into_iter().map(|b| b.id).collect())
            .unwrap_or_default();
        apply_engine(
            state,
            inner,
            &project,
            EngineEvent::Ready {
                project: project.clone(),
                beads,
                now_ms: 0,
            },
        );
    }
}

/// **The one config-resolution entry point** — every (re)load routes through here: project
/// creation, daemon boot, and a future Settings surface's explicit re-resolve (no hot-watch).
/// Resolves `{repo}/.orc/config` > `{repo}/.orc/config.local` > `{config_root}/config`, seeds the
/// fold (`configure` — config as data, no file I/O in the fold) and the launch slice, and emits
/// **`ProjectConfigResolved`** through the transactional seam — the `autonomy` column is updated in
/// the same transaction (an honest projection of resolved config; the log records every
/// resolution). A resolution failure is **loud** (named field + tier) and surfaced as an
/// ESCALATION on the project — the previous (or default) config stays in effect; nothing is
/// silently guessed.
fn resolve_project_config(inner: &mut Inner, project: &ProjectId) {
    // The system project is never orchestrated and has no repo (the typed class exemption).
    let Ok(Some(loc)) = inner.db.project_git(project) else {
        return;
    };
    let orc_dir = loc.repo_path.join(".orc");
    match crate::config::resolve(&orc_dir, inner.config_root.as_deref()) {
        Ok(resolved) => {
            let posture = resolved.orchestration.posture;
            // Retain the resolved orchestration slice for the read-only `ProjectConfig` query before
            // handing it to the fold (the fold treats it as data; the query reads it back).
            inner
                .orch_configs
                .insert(project.clone(), resolved.orchestration.clone());
            inner
                .engine
                .orch
                .configure(project.clone(), resolved.orchestration);
            inner
                .launch_configs
                .insert(project.clone(), resolved.launch);
            // The board roster (3b) — read when the fold emits `LaunchRoster` to expand the board.
            inner.rosters.insert(project.clone(), resolved.roster);
            // The budget slice (3c) — read by the cost-ingest evaluation to govern spend.
            inner.budgets.insert(project.clone(), resolved.budget);
            // The routed-hooks slice — read when the board launches to seed the Captain's synthesis
            // brief with the `bead_creation` hook (no longer resolved-and-discarded).
            inner.hooks.insert(project.clone(), resolved.hooks);
            let event = EventKind::ProjectConfigResolved {
                project: project.clone(),
                posture,
            };
            publish_domain(inner, project, event.clone());
            // Mirror the resolution into the fold's read model over the same ordered stream.
            let (next, _) = fold(
                &inner.engine,
                EngineEvent::Activity {
                    project: project.clone(),
                    event,
                    now_ms: 0,
                },
            );
            inner.engine = next;
        }
        Err(e) => {
            tracing::error!(project = %project, error = %e, "config resolution failed");
            if let Ok(deltas) = inner.db.emit_condition(
                project,
                ConditionKind::Escalation,
                &EntityRef::Project(project.clone()),
                Some(&format!("config resolution failed: {e}")),
            ) {
                broadcast(inner, deltas);
            }
        }
    }
}

/// Resume supervision after boot: replay journaled-but-unacked prompts exactly once, then spawn one
/// observation task per re-discovered **live** agent.
async fn resume_after_boot<H: AgentHost>(state: &Arc<AppState<H>>, reconciled: &[ReconciledAgent]) {
    let pending = {
        let inner = state.inner.lock().await;
        inner.db.pending_writes().unwrap_or_default()
    };
    for intent in pending {
        if state.host.send_prompt(&intent.pane, &intent.text).is_ok() {
            let inner = state.inner.lock().await;
            let _ = inner.db.ack_write(&intent.id);
        }
    }
    for agent in reconciled {
        if !agent.dead {
            tokio::spawn(supervise_pane(state.clone(), RunId::new(&agent.run)));
        }
    }
}

async fn ws_handler<H: AgentHost>(
    ws: WebSocketUpgrade,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    AxumQuery(params): AxumQuery<HashMap<String, String>>,
    headers: HeaderMap,
    State(state): State<Arc<AppState<H>>>,
) -> Response {
    let token = params.get("token").map(String::as_str);
    let origin = headers.get("origin").and_then(|v| v.to_str().ok());
    if state.auth.authorize(peer.ip(), token, origin).is_err() {
        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
    }
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket<H: AgentHost>(socket: WebSocket, state: Arc<AppState<H>>) {
    let (client_id, mut rx) = {
        let mut inner = state.inner.lock().await;
        inner.hub.connect(256)
    };
    let (mut sink, mut stream) = socket.split();
    // The per-connection replay watermark, keyed by **(topic, project)** — every (project, topic)
    // pair is its own sequence space in the durable log, so two projects' interleaved fleet deltas
    // never suppress each other.
    let mut delivered: HashMap<(Topic, ProjectId), Seq> = HashMap::new();

    loop {
        tokio::select! {
            maybe_delta = rx.recv() => {
                match maybe_delta {
                    Some(delta) => {
                        // Demux per `(project, topic)` — each pair its own sequence space (the wire
                        // Delta now carries the project scope a multi-project client needs).
                        let key = (delta.topic.clone(), delta.project.clone());
                        let seen = delivered.get(&key).copied().unwrap_or(Seq::ZERO);
                        if delta.seq > seen {
                            delivered.insert(key, delta.seq);
                            if send(&mut sink, ServerMessage::Delta(delta)).await.is_err() {
                                break;
                            }
                        }
                        // Now that we can write again, surface any backpressure drops as `Resync` for
                        // the exact `(project, topic)` pairs that lagged (closing the silent-drop gap).
                        if flush_resyncs(&state, &mut sink, client_id).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                }
            }
            msg = stream.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        if handle_text(&state, &mut sink, &text, &mut delivered).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                }
            }
        }
    }
}

type Sink = futures_util::stream::SplitSink<WebSocket, Message>;

async fn send(sink: &mut Sink, msg: ServerMessage) -> Result<(), axum::Error> {
    let text = serde_json::to_string(&msg).expect("serialize ServerMessage");
    sink.send(Message::Text(text)).await
}

/// Drain this connection's lagged `(project, topic)` pairs and send a `Resync` for each (the once-per-
/// drop lag signal, consumed when the socket can write again). The client re-subscribes from `from`
/// for a durable Fleet topic, or shows an honest "reconnected" seam for the ephemeral AgentStream.
async fn flush_resyncs<H: AgentHost>(
    state: &Arc<AppState<H>>,
    sink: &mut Sink,
    client_id: crate::hub::ClientId,
) -> Result<(), axum::Error> {
    let resyncs = {
        let mut inner = state.inner.lock().await;
        inner.hub.take_resyncs(client_id)
    };
    for resync in resyncs {
        send(sink, ServerMessage::Resync(resync)).await?;
    }
    Ok(())
}

async fn handle_text<H: AgentHost>(
    state: &Arc<AppState<H>>,
    sink: &mut Sink,
    text: &str,
    delivered: &mut HashMap<(Topic, ProjectId), Seq>,
) -> Result<(), axum::Error> {
    match serde_json::from_str::<ClientMessage>(text) {
        Ok(ClientMessage::Command(cmd)) => {
            let resp = handle_command(state, cmd).await;
            send(sink, resp).await
        }
        Ok(ClientMessage::Query(q)) => {
            let result = run_query(state, q.kind).await;
            send(
                sink,
                ServerMessage::QueryResult(QueryResult {
                    id: q.id,
                    kind: result,
                }),
            )
            .await
        }
        Ok(ClientMessage::Subscribe(sub)) => subscribe(state, sink, sub, delivered).await,
        Ok(ClientMessage::Unsubscribe(_)) => Ok(()),
        Err(e) => {
            send(
                sink,
                ServerMessage::Error(WireError::BadRequest {
                    detail: e.to_string(),
                }),
            )
            .await
        }
    }
}

/// Run a read-model query against the served projections (Phase 2: status + Inbox + goals + beads).
async fn run_query<H: AgentHost>(state: &Arc<AppState<H>>, kind: QueryKind) -> QueryResultKind {
    let inner = state.inner.lock().await;
    match kind {
        QueryKind::DaemonStatus => QueryResultKind::DaemonStatus {
            version: state.version.clone(),
            agents: inner.engine.len() as u32,
        },
        QueryKind::Projects => QueryResultKind::Projects {
            projects: inner.db.projects().unwrap_or_default(),
        },
        QueryKind::Inbox { project } => QueryResultKind::Inbox {
            needs_you: inner.db.needs_you(&project).unwrap_or(0),
            items: inner.db.inbox_entries(&project).unwrap_or_default(),
        },
        QueryKind::Goals { project } => QueryResultKind::Goals {
            goals: inner.db.goals(&project).unwrap_or_default(),
        },
        QueryKind::Beads { goal } => QueryResultKind::Beads {
            beads: inner.db.beads(&goal).unwrap_or_default(),
        },
        // ── UI read-projection cold queries (add-ui-read-projections) ──────────────────────────────
        QueryKind::Cost { scope } => QueryResultKind::Cost {
            rollup: cost_rollup(&inner, &scope),
        },
        QueryKind::Plan { goal } => QueryResultKind::Plan {
            // The plan is the deployed disk artifact; `None` is a valid pre-synthesis state.
            plan: read_goal_plan(&inner, &goal).map(|(plan, _version)| plan),
        },
        QueryKind::Roster { goal } => QueryResultKind::Roster {
            entries: roster(&inner, &goal),
        },
        QueryKind::Dependencies { goal } => QueryResultKind::Dependencies {
            edges: inner.db.dependencies(&goal).unwrap_or_default(),
        },
        QueryKind::GoalHistory { project } => QueryResultKind::GoalHistory {
            goals: inner.db.goal_history(&project).unwrap_or_default(),
        },
        QueryKind::ConditionHistory { project } => QueryResultKind::ConditionHistory {
            conditions: inner.db.condition_history(&project).unwrap_or_default(),
        },
        QueryKind::ProjectConfig { project } => QueryResultKind::ProjectConfig {
            config: project_config_view(&inner, &project),
        },
        // The bounded War-Log cold seed (BF-3): the last `limit` Fleet rows, oldest→newest, folded
        // through the same War-Log reducer as the live stream.
        QueryKind::RecentActivity { project, limit } => QueryResultKind::RecentActivity {
            items: inner
                .db
                .recent_activity(&project, limit)
                .unwrap_or_default(),
        },
    }
}

/// Build a [`CostRollup`] for a scope: the honest rolled-up figure (from the persisted `cost_turn`
/// leaf) **plus** the applicable cap + alert threshold from the scope's resolved [`BudgetConfig`] — so
/// the meter renders "spend vs cap" in one read. The workspace scope windows over the current UTC
/// month (the monthly cap window); contained scopes are all-time. The applicable cap is the
/// workspace-monthly cap for a workspace scope, else the project cap (the tighter applicable cap).
fn cost_rollup(inner: &Inner, scope: &EntityRef) -> CostRollup {
    let project = inner.db.entity_project(scope).ok().flatten();
    let budget = project
        .as_ref()
        .and_then(|p| inner.budgets.get(p).copied())
        .unwrap_or_default();
    let (cap, since_ms) = match scope {
        EntityRef::Workspace(_) => (
            budget.workspace_monthly_cap_usd,
            Some(orc_cost::utc_month_floor_ms(inner.db.clock_now_ms())),
        ),
        _ => (budget.project_cap_usd, None),
    };
    let figure = inner
        .db
        .cost_rollup_figure(scope, since_ms)
        .unwrap_or(orc_protocol::domain::CostFigure::Unavailable);
    CostRollup {
        scope: scope.clone(),
        figure,
        cap,
        alert_threshold: budget.alert_threshold,
    }
}

/// The goal's **live** roster: each run bound to the goal (or a bead under it) that is currently live
/// (in the pane registry), enriched with its `run_state` from the fleet health fold (the store binding
/// owns role/entity/harness; liveness is the live fleet's).
fn roster(inner: &Inner, goal: &GoalId) -> Vec<RosterEntry> {
    inner
        .db
        .goal_run_bindings(goal)
        .unwrap_or_default()
        .into_iter()
        .filter(|(run, _, _, _)| inner.panes.contains_key(run))
        .map(|(run, role, inhabits, harness)| RosterEntry {
            run_state: inner.engine.run_state(&run).unwrap_or(RunState::Idle),
            run,
            role,
            inhabits,
            harness,
        })
        .collect()
}

/// The read-only `ProjectConfig` view — posture + gate modes + caps + rounds (from the retained
/// resolved orchestration/budget slices) and the lifecycle health timeouts/max-workers (from the
/// fleet `HealthPolicy`). Editing is a Phase-5 Settings + config-write concern; this only reads.
fn project_config_view(inner: &Inner, project: &ProjectId) -> ProjectConfigView {
    let orch = inner.orch_configs.get(project).cloned().unwrap_or_default();
    let budget = inner.budgets.get(project).copied().unwrap_or_default();
    let policy = inner.engine.policy();
    let gate_mode = |g: Gate| match g {
        Gate::Ask => GateMode::Ask,
        Gate::Auto => GateMode::Auto,
    };
    ProjectConfigView {
        project: project.clone(),
        posture: orch.posture,
        budget,
        dispatch_gate: gate_mode(orch.gates.dispatch),
        merge_gate: gate_mode(orch.gates.merge),
        max_workers: orch.max_workers,
        max_review_rounds: orch.max_review_rounds,
        max_goal_rounds: orch.max_goal_rounds,
        stall_ms: policy.stall_ms.min(u32::MAX as u64) as u32,
        restart_ms: policy.restart_ms.min(u32::MAX as u64) as u32,
    }
}

/// Snapshot-then-delta for one **`(project, topic)` pair**: send that pair's durable head, replay the
/// events after the client's `from` cursor (Fleet only — agent output is ephemeral), and set the
/// per-pair watermark — honored against the durable per-`(project, topic)` cursor store, so a
/// reconnecting client resumes **every** subscribed project's stream with no gap or duplicate,
/// including across a daemon restart.
async fn subscribe<H: AgentHost>(
    state: &Arc<AppState<H>>,
    sink: &mut Sink,
    sub: Subscribe,
    delivered: &mut HashMap<(Topic, ProjectId), Seq>,
) -> Result<(), axum::Error> {
    let from = sub.from.unwrap_or(Seq::ZERO).value() as i64;
    let project = sub.project.clone();
    let (head, replay) = {
        let inner = state.inner.lock().await;
        match &sub.topic {
            Topic::Fleet => {
                let head = inner.db.load_cursor(project.as_str(), "fleet").unwrap_or(0);
                let replay: Vec<Delta> = inner
                    .db
                    .read_since(project.as_str(), "fleet", from)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(seq, event)| Delta {
                        project: project.clone(),
                        topic: Topic::Fleet,
                        seq: Seq(seq as u32),
                        event,
                        // Resume replay carries no provenance (War-Log correlation is a live-fold
                        // concern; the durable cursor replay is for gap-free resume, not attribution).
                        caused_by: None,
                    })
                    .collect();
                (head as u32, replay)
            }
            // Agent output is ephemeral; no durable replay (the pipe-pane log is the durable record).
            Topic::AgentStream { run } => {
                (inner.output_seq.get(run).copied().unwrap_or(0), Vec::new())
            }
        }
    };
    send(
        sink,
        ServerMessage::Snapshot(Snapshot {
            project: project.clone(),
            topic: sub.topic.clone(),
            seq: Seq(head),
        }),
    )
    .await?;
    for delta in replay {
        delivered.insert((delta.topic.clone(), project.clone()), delta.seq);
        send(sink, ServerMessage::Delta(delta)).await?;
    }
    let entry = delivered.entry((sub.topic, project)).or_insert(Seq::ZERO);
    if Seq(head) > *entry {
        *entry = Seq(head);
    }
    Ok(())
}

/// Handle one wire command. The match is **exhaustive over the command families** (the union is
/// split by family), so routing an agent-control command to the store seam — the deployed FATAL
/// silent drop — is no longer expressible.
async fn handle_command<H: AgentHost>(state: &Arc<AppState<H>>, cmd: Command) -> ServerMessage {
    let mut inner = state.inner.lock().await;

    // Durable idempotency pre-check: a re-delivered key (including across a restart) replays its
    // original disposition with no second effect.
    if let Some(prev) = inner
        .db
        .idempotency_outcome(&cmd.idempotency_key)
        .unwrap_or(None)
    {
        return ServerMessage::CommandResult(CommandResult {
            id: cmd.id,
            outcome: orc_store::seam::replay(prev),
        });
    }

    // Stamp the War-Log provenance correlation for this command's whole post-commit cascade — minted
    // from `Command.id` (NOT the dedup idempotency_key), threaded through the imperative shell under the
    // connection lock (the `inner` lock held for the whole cascade), and cleared once the command
    // completes so autonomous/liveness appends carry NULL. The lock serializes cascades → unambiguous.
    inner
        .db
        .set_correlation(Some(CorrelationId::new(cmd.id.clone())));

    let outcome = match &cmd.kind {
        // ── The agent-control family: supervisor effects + the fold's human inputs. ──────────────
        CommandKind::AgentControl(agent) => match agent {
            AgentCommand::Ping { .. } => {
                let _ = inner
                    .db
                    .record_idempotency(&cmd.idempotency_key, &CommandOutcome::Applied);
                CommandOutcome::Applied
            }
            AgentCommand::Launch {
                harness,
                role,
                inhabits,
                label,
                persona,
                kickoff,
            } => launch_run(
                state,
                &mut inner,
                &cmd.idempotency_key,
                *harness,
                *role,
                inhabits,
                label,
                persona,
                kickoff.as_deref(),
                0,
            ),
            AgentCommand::SendPrompt { run, text } => {
                let outcome =
                    deliver_prompt(state, &mut inner, cmd.idempotency_key.as_str(), run, text);
                let _ = inner.db.record_idempotency(&cmd.idempotency_key, &outcome);
                outcome
            }
            AgentCommand::AnswerPrompt { run, answer } => {
                let outcome = answer_run(state, &inner, run, answer);
                let _ = inner.db.record_idempotency(&cmd.idempotency_key, &outcome);
                outcome
            }
            AgentCommand::Halt { run } => {
                if inner.panes.contains_key(run) {
                    let project = inner.db.run_project(run).unwrap_or(system_project());
                    apply_engine(
                        state,
                        &mut inner,
                        &project,
                        EngineEvent::HaltRequested { run: run.clone() },
                    );
                    let _ = inner
                        .db
                        .record_idempotency(&cmd.idempotency_key, &CommandOutcome::Applied);
                    CommandOutcome::Applied
                } else {
                    unknown_run(run)
                }
            }
            AgentCommand::Approve { on, plan_version } => {
                let outcome = approve_entity(state, &mut inner, on, *plan_version, 0);
                let _ = inner.db.record_idempotency(&cmd.idempotency_key, &outcome);
                outcome
            }
            AgentCommand::ProvideAnswer { on, text } => {
                let outcome = provide_answer(state, &mut inner, on, text, 0);
                let _ = inner.db.record_idempotency(&cmd.idempotency_key, &outcome);
                outcome
            }
        },
        // ── The entity-lifecycle family: the single-transaction seam (idempotency + write-model +
        // activity append + live projection committed together), fed back into the fold. ──────────
        CommandKind::Entity(entity) => {
            apply_entity(state, &mut inner, &cmd.idempotency_key, entity, None, 0)
        }
    };
    // Clear the cascade correlation so subsequent autonomous/liveness appends carry NULL provenance.
    inner.db.set_correlation(None);
    drop(inner);

    ServerMessage::CommandResult(CommandResult {
        id: cmd.id,
        outcome,
    })
}

fn system_project() -> ProjectId {
    ProjectId::new(SYSTEM_PROJECT_ID)
}

fn rejected(e: anyhow::Error) -> CommandOutcome {
    CommandOutcome::Rejected {
        reason: e.to_string(),
    }
}

fn rejected_str(reason: String) -> CommandOutcome {
    CommandOutcome::Rejected { reason }
}

fn unknown_run(run: &RunId) -> CommandOutcome {
    CommandOutcome::Rejected {
        reason: format!("unknown run: {run}"),
    }
}

/// Broadcast a batch of committed deltas to subscribers (only after the store transaction
/// committed), each scoped by the project whose sequence space its seq belongs to.
fn broadcast(inner: &mut Inner, deltas: Vec<AppendedEvent>) {
    for d in deltas {
        inner.hub.broadcast(Delta {
            project: d.project,
            topic: d.topic,
            seq: Seq(d.seq as u32),
            event: d.event,
            // Echo the War-Log provenance the seam stamped on the append (the command that rooted this
            // event's cascade; `None` for autonomous/liveness appends).
            caused_by: d.caused_by,
        });
    }
}

/// Durably append an engine-emitted domain event (applying the store's mechanical condition mappings)
/// and broadcast every resulting delta. Domain events stream on `Topic::Fleet`.
fn publish_domain(inner: &mut Inner, project: &ProjectId, event: EventKind) {
    if let Ok(deltas) = inner.db.record_engine_event(project, &Topic::Fleet, &event) {
        broadcast(inner, deltas);
    }
}

/// Broadcast a chunk of **raw terminal bytes** on a run's ephemeral per-run stream (never persisted).
/// The per-run topic is its own sequence space; the run's project scopes it. `publish_output` keeps
/// only its broadcast role — the byte-boundary discipline lives in the [`tail_output`] tail.
fn publish_output(inner: &mut Inner, run: &RunId, bytes: TerminalBytes) {
    let seq = inner.output_seq.entry(run.clone()).or_insert(0);
    *seq += 1;
    let seq = Seq(*seq);
    let project = inner
        .db
        .run_project(run)
        .unwrap_or_else(|_| system_project());
    inner.hub.broadcast(Delta {
        project,
        topic: Topic::AgentStream { run: run.clone() },
        seq,
        // Agent terminal output is never command-rooted — no provenance correlation.
        caused_by: None,
        event: EventKind::AgentOutput {
            run: run.clone(),
            bytes,
        },
    });
}

/// Tail a run's durable raw `pipe-pane <run>.log` and broadcast every **valid-UTF-8** prefix as raw
/// [`TerminalBytes`] (BF-4). The per-run byte offset + partial-UTF-8 carry buffer (held in [`Inner`])
/// guarantee every emitted chunk is valid UTF-8 and no byte is dropped or duplicated: the read is
/// prepended with the prior carry, split at the last valid UTF-8 boundary, the valid prefix emitted,
/// and the remainder retained as the next carry. The durable-log read is the supervisor effect; this
/// only sequences and broadcasts.
fn tail_output<H: AgentHost>(state: &Arc<AppState<H>>, inner: &mut Inner, run: &RunId) {
    let from = inner.output_offset.get(run).copied().unwrap_or(0);
    let Ok((fresh, new_offset)) = state.host.read_output_tail(run.as_str(), from) else {
        return;
    };
    if fresh.is_empty() {
        return;
    }
    inner.output_offset.insert(run.clone(), new_offset);
    // Prepend the carried partial-UTF-8 remainder, then split at the last valid UTF-8 boundary.
    let mut buf = inner.output_carry.remove(run).unwrap_or_default();
    buf.extend_from_slice(&fresh);
    let valid_up_to = match std::str::from_utf8(&buf) {
        Ok(_) => buf.len(),
        Err(e) => e.valid_up_to(),
    };
    let remainder = buf.split_off(valid_up_to);
    if !remainder.is_empty() {
        inner.output_carry.insert(run.clone(), remainder);
    }
    if buf.is_empty() {
        return;
    }
    // `buf` is valid UTF-8 by construction (we split at the last valid boundary).
    let text = String::from_utf8(buf).expect("split at a UTF-8 boundary");
    publish_output(inner, run, TerminalBytes::new(text));
}

/// Run an engine event through the pure fold and perform the effects it emits: publishing domain
/// events durably, executing `Respawn`/`Reap` through the host, and mapping the `Capacity` effect to a
/// `Capacity` condition (the mechanical mapping). The api owns no tmux/process effects.
fn apply_engine<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    project: &ProjectId,
    event: EngineEvent,
) {
    apply_engine_at(state, inner, project, event, 0)
}

/// As [`apply_engine`], but threading the observation time (`now_ms`) the orchestration fold stamps its
/// inputs with (clock-as-data). The orchestration loop is closed here: a fold-emitted `Domain` command
/// is applied through the seam and its resulting activity events are fed **back** into the fold (so its
/// read model stays current and follow-ons like wave dispatch fire).
fn apply_engine_at<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    project: &ProjectId,
    event: EngineEvent,
    now_ms: u64,
) {
    let (next, commands) = fold(&inner.engine, event);
    inner.engine = next;
    for cmd in commands {
        match cmd {
            EngineCommand::Publish(event) => publish_domain(inner, project, event),
            EngineCommand::Respawn { run } => {
                if let Some(pane) = inner.panes.get(&run).cloned() {
                    let knobs = launch_knobs_for_run(inner, &run);
                    if let Ok(new_pane) = state.host.respawn(&pane, &knobs) {
                        inner.panes.insert(run, new_pane);
                    }
                }
            }
            EngineCommand::Reap { run } => {
                if let Some(pane) = inner.panes.get(&run).cloned() {
                    let _ = state.host.reap(&pane);
                }
                inner.panes.remove(&run);
            }
            // ── Phase 3a: orchestration effects ───────────────────────────────────────────────────
            EngineCommand::Domain(kind) => apply_domain(state, inner, project, kind, now_ms),
            EngineCommand::EvaluateReady { project: p } => {
                // Run the deployed `ready` query and feed the result back so the fold dispatches under
                // the cap (the engine never re-implements the query).
                if let Ok(ready) = inner.db.ready(&p) {
                    let beads = ready.into_iter().map(|r| r.id).collect();
                    apply_engine_at(
                        state,
                        inner,
                        project,
                        EngineEvent::Ready {
                            project: p,
                            beads,
                            now_ms,
                        },
                        now_ms,
                    );
                }
            }
            EngineCommand::Git(op) => apply_git(state, inner, op, now_ms),
            // ── Phase 3b: the co-planning board (edge expansions of fold intents) ──────────────────
            EngineCommand::PlanArtifact { goal, plan } => write_plan_artifacts(inner, &goal, &plan),
            EngineCommand::LaunchRoster { goal } => launch_roster(state, inner, &goal, now_ms),
            EngineCommand::ReapBoard { goal } => reap_board(state, inner, &goal),
            EngineCommand::DecomposePlan { goal, plan } => {
                decompose_plan(state, inner, &goal, &plan, now_ms)
            }
        }
    }
}

/// Execute a fold-emitted command. The match is **exhaustive over the families**: the entity family
/// goes through the transactional store seam (its activity fed back into the fold), the agent-control
/// family through **the same one-path helpers the client verbs use** (one function, two callers — a
/// fold emission can never drift into a mirror). Live-path commands get a fresh idempotency key (each
/// applies once; client re-delivery idempotency is the wire envelope's concern, not the fold's).
fn apply_domain<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    project: &ProjectId,
    kind: CommandKind,
    now_ms: u64,
) {
    match kind {
        CommandKind::Entity(cmd) => {
            let key = fresh_key();
            let _ = apply_entity(state, inner, &key, &cmd, Some(project), now_ms);
        }
        CommandKind::AgentControl(cmd) => match cmd {
            // The fold emits `Launch`/`SendPrompt` on the live path today; every verb routes through
            // the shared helpers regardless, so each has exactly one implementation.
            AgentCommand::Launch {
                harness,
                role,
                inhabits,
                label,
                persona,
                kickoff,
            } => {
                let key = fresh_key();
                let _ = launch_run(
                    state,
                    inner,
                    &key,
                    harness,
                    role,
                    &inhabits,
                    &label,
                    &persona,
                    kickoff.as_deref(),
                    now_ms,
                );
            }
            AgentCommand::SendPrompt { run, text } => {
                let key = fresh_key();
                let _ = deliver_prompt(state, inner, key.as_str(), &run, &text);
            }
            AgentCommand::AnswerPrompt { run, answer } => {
                let _ = answer_run(state, inner, &run, &answer);
            }
            AgentCommand::Halt { run } => apply_engine_at(
                state,
                inner,
                project,
                EngineEvent::HaltRequested { run },
                now_ms,
            ),
            AgentCommand::Approve { on, plan_version } => {
                let _ = approve_entity(state, inner, &on, plan_version, now_ms);
            }
            AgentCommand::ProvideAnswer { on, text } => {
                let _ = provide_answer(state, inner, &on, &text, now_ms);
            }
            AgentCommand::Ping { .. } => {}
        },
    }
}

/// The launch knobs from a project's resolved `LaunchConfig` slice (defaults if unseeded).
fn launch_knobs_for_project(inner: &Inner, project: &ProjectId) -> LaunchKnobs {
    inner
        .launch_configs
        .get(project)
        .map(|l| LaunchKnobs {
            yolo: l.yolo,
            yolo_flags: l.yolo_flags.clone(),
            agent_flags: l.agent_flags.clone(),
            template: l.template.clone(),
        })
        .unwrap_or_default()
}

/// The launch knobs for a run (via its bound project) — what a respawn preserves.
fn launch_knobs_for_run(inner: &Inner, run: &RunId) -> LaunchKnobs {
    inner
        .db
        .run_project(run)
        .ok()
        .map(|p| launch_knobs_for_project(inner, &p))
        .unwrap_or_default()
}

/// A fresh idempotency key for a live-path (fold-emitted) command — each applies exactly once.
fn fresh_key() -> IdempotencyKey {
    IdempotencyKey::new(format!("orc-{}", ulid::Ulid::new()))
}

/// **The one launch path** — every agent spawn, client-sent or fold-emitted, runs through here (one
/// function, two callers — never a mirrored second implementation): spawn via the host, fold
/// `AgentSpawned` into fleet health (computing `over_cap` → Capacity), persist the run→entity binding
/// atomically (`apply_spawn` — recording the **bound review round** for a reviewer), and start
/// `supervise_pane` — so every launched run is stall/Dead-detected from birth
/// (zero-problematic-state; an un-health-folded launch would be an unsupervised orphan). A
/// dispatched engineer is additionally **assigned** its bead, whose `BeadAssigned` activity drives
/// the fold's brief delivery + Building transition; a launch carrying a **kickoff** brief has it
/// delivered readiness-gated right after the spawn (how an ephemeral reviewer learns what to do).
#[allow(clippy::too_many_arguments)]
fn launch_run<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    key: &IdempotencyKey,
    harness: Harness,
    role: AgentRole,
    inhabits: &EntityRef,
    label: &str,
    persona: &PersonaRef,
    kickoff: Option<&str>,
    now_ms: u64,
) -> CommandOutcome {
    let run_id = RunId::new(format!("run-{}", ulid::Ulid::new()));
    // The launch paths come from the MODEL: a bead-inhabiting run gets its **recorded** worktree as
    // cwd (never recomputed from the rule), and the project's repo root scopes the `.orc/` persona
    // override (`None` for the system project — the typed exemption).
    let project_root = inner
        .db
        .entity_project(inhabits)
        .ok()
        .flatten()
        .and_then(|p| inner.db.project_git(&p).ok().flatten())
        .map(|loc| loc.repo_path);
    let cwd = match inhabits {
        EntityRef::Bead(bead) => inner
            .db
            .bead_provision(bead)
            .ok()
            .flatten()
            .map(|p| PathBuf::from(p.worktree)),
        EntityRef::Workspace(_) | EntityRef::Project(_) | EntityRef::Goal(_) => None,
    };
    // The launch knobs are the project's resolved `LaunchConfig` slice (seeded by the loader).
    let knobs = inner
        .db
        .entity_project(inhabits)
        .ok()
        .flatten()
        .map(|p| launch_knobs_for_project(inner, &p))
        .unwrap_or_default();
    let req = LaunchRequest {
        run_id: run_id.as_str().to_owned(),
        harness,
        role,
        label: label.to_owned(),
        persona: persona.clone(),
        cwd,
        project_root,
        knobs,
    };
    let pane = match state.host.launch(&req) {
        Ok(pane) => pane,
        Err(e) => return rejected(e),
    };
    inner.panes.insert(run_id.clone(), pane);
    // Fold to track fleet health (the worker cap is enforced per project at dispatch, in `ready`).
    let (next, _) = fold(
        &inner.engine,
        EngineEvent::AgentSpawned {
            run: run_id.clone(),
            role,
            harness,
        },
    );
    inner.engine = next;
    // Persist binding + AgentSpawned atomically at spawn; broadcast after.
    let outcome = match inner.db.apply_spawn(key, &run_id, inhabits, role, harness) {
        Ok(applied) => {
            broadcast(inner, applied.deltas);
            applied.outcome
        }
        Err(e) => return rejected_str(e.to_string()),
    };
    // A launch carrying a kickoff brief (a fold-launched ephemeral reviewer) has it delivered
    // through the journaled, readiness-gated write path right after the spawn.
    if let Some(text) = kickoff {
        let intent = fresh_key();
        let _ = deliver_prompt(state, inner, intent.as_str(), &run_id, text);
    }
    // A dispatched engineer is assigned the bead it inhabits: the resulting `BeadAssigned` activity
    // folds into the brief delivery + the Building transition (ephemeral reviewers/resolvers also
    // inhabit the bead but never become its assignee — the assignee is the run *working* it).
    if role == AgentRole::Engineer {
        if let EntityRef::Bead(bead) = inhabits {
            if let Ok(Some(project)) = inner.db.entity_project(inhabits) {
                let assign = EntityCommand::AssignBead {
                    project: project.clone(),
                    bead: bead.clone(),
                    run: Some(run_id.clone()),
                };
                let assign_key = fresh_key();
                let _ = apply_entity(state, inner, &assign_key, &assign, Some(&project), now_ms);
            }
        }
    }
    // Supervise from birth: stream output + fold liveness facts until death/reap.
    tokio::spawn(supervise_pane(state.clone(), run_id));
    outcome
}

/// Deliver a prompt to a run's pane through the journaled write path (journal → readiness-gated
/// send → ack), shared by the client `SendPrompt` and the fold-emitted one.
fn deliver_prompt<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    intent_id: &str,
    run: &RunId,
    text: &str,
) -> CommandOutcome {
    let Some(pane) = inner.panes.get(run).cloned() else {
        return unknown_run(run);
    };
    let intent = orc_store::WriteIntent {
        id: intent_id.to_owned(),
        run: run.as_str().to_owned(),
        pane: pane.clone(),
        text: text.to_owned(),
    };
    let _ = inner.db.journal_write(&intent);
    match state.host.send_prompt(&pane, text) {
        Ok(()) => {
            let _ = inner.db.ack_write(&intent.id);
            CommandOutcome::Applied
        }
        Err(e) => rejected(e),
    }
}

/// Answer a running agent's prompt with a typed answer (the harness's recorded grammar; fails safe).
fn answer_run<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &Inner,
    run: &RunId,
    answer: &PromptAnswer,
) -> CommandOutcome {
    match inner.panes.get(run) {
        Some(pane) => match state.host.answer_prompt(pane, answer) {
            Ok(()) => CommandOutcome::Applied,
            Err(e) => rejected(e),
        },
        None => unknown_run(run),
    }
}

/// The wire producer of [`EngineEvent::Approve`]: an explicit human approval releasing a withheld
/// Interactive gate (merge / delivery / plan / goal-review) on an entity.
fn approve_entity<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    on: &EntityRef,
    plan_version: Option<u32>,
    now_ms: u64,
) -> CommandOutcome {
    let project = inner
        .db
        .entity_project(on)
        .ok()
        .flatten()
        .unwrap_or_else(system_project);
    apply_engine_at(
        state,
        inner,
        &project,
        EngineEvent::Approve {
            on: on.clone(),
            plan_version,
            now_ms,
        },
        now_ms,
    );
    CommandOutcome::Applied
}

// ── Phase 3c: budget governance (the cost context's verdict → the engine, never blocking the fold) ────

/// Evaluate a project's spend (and its workspace's) against the resolved [`BudgetConfig`] caps and feed
/// the verdict to the engine: a fresh **Exceeded** opens the scope's circuit-breaker (`BudgetExceeded`);
/// a return to **Within** while paused lifts it autonomously (`BudgetCleared`); an **Alerting** crossing
/// is an informational notice (the Inbox row is Phase-4). Cost stays a separate context — it produces a
/// verdict the shell turns into a domain event; it never blocks the pure fold.
fn govern_budget<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    project: &ProjectId,
    now_ms: u64,
) {
    let budgets = inner.budgets.get(project).copied().unwrap_or_default();
    let project_spend = inner.db.project_spend_usd(project).unwrap_or(0.0);
    govern_scope(
        state,
        inner,
        project,
        EntityRef::Project(project.clone()),
        project_spend,
        budgets.project_cap_usd,
        budgets.alert_threshold,
        now_ms,
    );
    // The workspace monthly cap (root-tier; the same for every project in the workspace), evaluated
    // over a **wall-clock month window**: only spend since the start of the current UTC calendar month
    // (the floor derived from the store's injected `Clock`, passed to `orc_cost` as data) counts —
    // prior-month spend does not, so a month roll lowers effective spend with no new telemetry.
    if budgets.workspace_monthly_cap_usd.is_some() {
        if let Some(workspace) = project_workspace(inner, project) {
            let since_ms = orc_cost::utc_month_floor_ms(inner.db.clock_now_ms());
            let ws_spend = inner
                .db
                .workspace_spend_usd(&workspace, since_ms)
                .unwrap_or(0.0);
            govern_scope(
                state,
                inner,
                project,
                EntityRef::Workspace(workspace),
                ws_spend,
                budgets.workspace_monthly_cap_usd,
                budgets.alert_threshold,
                now_ms,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)] // a governance step over one scope's full (spend, cap, alert) tuple
fn govern_scope<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    project: &ProjectId,
    on: EntityRef,
    spend_usd: f64,
    cap_usd: Option<f64>,
    alert_threshold: Option<f64>,
    now_ms: u64,
) {
    use orc_cost::BudgetStatus;
    let paused = inner.engine.orch.budget_scope_open(&on);
    let status = orc_cost::evaluate(spend_usd, cap_usd, alert_threshold);
    // ── The pausing hard-cap circuit-breaker (the deployed `Escalation{cause: Budget}` path). ──
    match status {
        // A fresh hard-cap crossing — open the circuit-breaker (once; the open condition IS the pause).
        BudgetStatus::Exceeded if !paused => apply_engine_at(
            state,
            inner,
            project,
            EngineEvent::BudgetExceeded {
                project: project.clone(),
                on: on.clone(),
                now_ms,
            },
            now_ms,
        ),
        // Spend back under the cap while paused — the autonomous un-pause (never a human Approve).
        BudgetStatus::Within if paused => apply_engine_at(
            state,
            inner,
            project,
            EngineEvent::BudgetCleared {
                project: project.clone(),
                on: on.clone(),
                now_ms,
            },
            now_ms,
        ),
        _ => {}
    }
    // ── The soft alert as a non-pausing `BudgetAlert` FYI condition (board D2) — ORTHOGONAL to the
    // pausing escalation: emitted **at most once while open** (`open`-guarded) when spend is in the
    // alerting band, and resolved whenever the scope is NOT alerting — spend `Within` (dropped /
    // cap-raised / month-rolled) **OR `Exceeded`** (the hard cap took over; resolving on Exceeded-too
    // means a hard-cap crossing never strands an open alert). Dispatch never pauses on `BudgetAlert`
    // (the circuit-breaker keys only on `Escalation{cause: Budget}`). This replaces the deployed
    // `tracing::info!(... "Inbox surfacing is Phase-4")` stub. ──
    let alerting = matches!(status, BudgetStatus::Alerting { .. });
    // The authoritative open-condition check (the `condition` table) — independent of the fold's
    // in-memory read model, which only tracks projects it has materialized.
    let alert_open = inner
        .db
        .condition_open(project, ConditionKind::BudgetAlert, &on)
        .unwrap_or(false);
    if alerting && !alert_open {
        let key = fresh_key();
        let _ = apply_entity(
            state,
            inner,
            &key,
            &EntityCommand::EmitCondition {
                project: project.clone(),
                kind: ConditionKind::BudgetAlert,
                on: on.clone(),
                detail: None,
                cause: Some(ConditionCause::Budget),
            },
            Some(project),
            now_ms,
        );
    } else if !alerting && alert_open {
        let key = fresh_key();
        let _ = apply_entity(
            state,
            inner,
            &key,
            &EntityCommand::ResolveCondition {
                project: project.clone(),
                trigger: AutoResolveTrigger::BudgetAlertCleared,
                on,
            },
            Some(project),
            now_ms,
        );
    }
}

/// The **budget re-evaluation pass** (3c) — a directly-callable sweep that recomputes every project's
/// spend against its caps (the workspace cap over the **current UTC month**, floored from the store
/// `Clock`) and, via `govern_scope`, emits `BudgetCleared` for any scope whose open budget escalation
/// is now under cap — so a **month roll or a raised cap un-pauses an idle fleet** with no new
/// telemetry (the gap a spend-only trigger leaves open). Idempotent: `govern_scope` acts only on a
/// transition (reusing the open-escalation `paused` guard), so repeated passes over an unchanged state
/// emit nothing. The production cadence is the watchdog tick ([`budget_watchdog`]); tests call this
/// **directly** after advancing a `FixedClock` (never awaiting the tokio interval — no sleeps).
fn reevaluate_budgets<H: AgentHost>(state: &Arc<AppState<H>>, inner: &mut Inner, now_ms: u64) {
    let projects: Vec<ProjectId> = inner
        .db
        .projects()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.id)
        .collect();
    for project in projects {
        govern_budget(state, inner, &project, now_ms);
    }
}

/// The bounded cost-meter cadence (~10s) — `CostUpdated` is emitted at most this often per project,
/// never per-token (a chatty fleet would otherwise flood the stream).
const COST_DELTA_CADENCE_MS: u64 = 10_000;

/// Emit the **spend-only** `CostUpdated` deltas (G2) for the scopes a run's ingest moves — the run's
/// project, and (when the run inhabits a bead) the bead and its goal — at the bounded ~10s cadence
/// (throttled per project). The cap/threshold are NOT shipped here (they ride the `Cost{scope}` query);
/// workspace cost is cross-project and **query-only** (no per-project Fleet delta). A spend figure is
/// the honest availability union (never a fabricated `$0`).
fn emit_cost_updates(inner: &mut Inner, run: &RunId, project: &ProjectId) {
    let now = inner.db.clock_now_ms().max(0) as u64;
    let last = inner.last_cost_emit_ms.get(project).copied().unwrap_or(0);
    if now.saturating_sub(last) < COST_DELTA_CADENCE_MS && last != 0 {
        return;
    }
    inner.last_cost_emit_ms.insert(project.clone(), now);
    // The contained scopes the ingest moves: always the project; the bead + its goal when the run
    // inhabits a bead; the goal when it inhabits a goal. (Workspace is query-only.)
    let mut scopes = vec![EntityRef::Project(project.clone())];
    if let Ok(Some(entity)) = inner.db.run_entity(run) {
        match entity {
            EntityRef::Bead(bead) => {
                if let Some(goal) = inner.engine.orch.bead_goal(&bead) {
                    scopes.push(EntityRef::Goal(goal));
                }
                scopes.push(EntityRef::Bead(bead));
            }
            EntityRef::Goal(goal) => scopes.push(EntityRef::Goal(goal)),
            EntityRef::Workspace(_) | EntityRef::Project(_) => {}
        }
    }
    for scope in scopes {
        let spend = inner
            .db
            .cost_rollup_figure(&scope, None)
            .unwrap_or(orc_protocol::domain::CostFigure::Unavailable);
        publish_domain(inner, project, EventKind::CostUpdated { scope, spend });
    }
}

/// A project's workspace (for the workspace-cap rollup) — read from the durable project record.
fn project_workspace(
    inner: &Inner,
    project: &ProjectId,
) -> Option<orc_protocol::domain::WorkspaceId> {
    inner
        .db
        .projects()
        .ok()?
        .into_iter()
        .find(|p| &p.id == project)
        .map(|p| p.workspace)
}

// ── Phase 3b: the co-planning board — edge expansions of the fold's typed intents ─────────────────────

/// The stable project-relative directory for a goal's plan artifacts: `{repo}/.orc/goals/<goal_id>/`.
fn goal_plan_dir(inner: &Inner, goal: &GoalId) -> Option<PathBuf> {
    let project = inner
        .db
        .entity_project(&EntityRef::Goal(goal.clone()))
        .ok()
        .flatten()?;
    let loc = inner.db.project_git(&project).ok().flatten()?;
    Some(loc.repo_path.join(".orc").join("goals").join(goal.as_str()))
}

/// The Scout's investigation findings for a goal (G5) — the durable `investigation.md` artifact the
/// Investigate Scout records at the goal's stable path, read back to **seed the board's planning
/// input** (the investigation becomes the board's context). `None` until/unless the Scout wrote one
/// (the board then plans from the goal seed alone). Read verbatim — never parsed.
fn read_goal_investigation(inner: &Inner, goal: &GoalId) -> Option<String> {
    let path = goal_plan_dir(inner, goal)?.join("investigation.md");
    let text = std::fs::read_to_string(path).ok()?;
    (!text.trim().is_empty()).then_some(text)
}

/// The goal's live **Captain** run (the only agent of the captain↔project tier), found by its durable
/// binding (`role=Captain`, inhabiting the goal) — the run the board-launch seam prompts to synthesize
/// and the run `execute_delivery` later drives.
fn captain_for_goal(inner: &Inner, goal: &GoalId) -> Option<RunId> {
    let on = EntityRef::Goal(goal.clone());
    inner
        .panes
        .keys()
        .find(|run| {
            matches!(
                inner.db.run_binding(run),
                Ok(Some(b)) if b.role == Some(AgentRole::Captain) && b.entity == on
            )
        })
        .cloned()
}

/// The Captain's **synthesis brief** — instructs the goal's Captain to read the board's deliberation
/// and the scout's investigation context, then author `plan.json` (each bead's description **and
/// acceptance criteria**) and signal completion. The routed `bead_creation` hook (verbatim, unparsed)
/// supplies the project's bead-authoring guidance — its only consumer (`lifecycle-engine`), so a
/// configured hook reaches the agent that authors the plan rather than being resolved-and-dropped.
fn captain_synthesis_brief(investigation: Option<&str>, bead_creation: Option<&Hook>) -> String {
    let mut out = String::from(
        "The Architecture Board is deliberating on this goal in their panes. Read their positions, \
         synthesize one plan, and write it to `plan.json` at the goal's plan directory — each bead \
         carrying a real description and acceptance criteria — then signal completion so the plan is \
         presented.",
    );
    if let Some(ctx) = investigation {
        out.push_str("\n\n## Investigation context (from the Scout)\n");
        out.push_str(ctx);
    }
    if let Some(hook) = bead_creation {
        out.push_str("\n\n## How to author the plan's beads\n");
        out.push_str(hook.text());
    }
    out
}

/// `PlanArtifact`: write `plan.json` (the value) + `plan.md` (a deterministic `render(value)` — no
/// twin sync) at the goal's stable path. A **write-only** edge effect; failures are logged, never
/// folded (the fold performs no I/O). Never re-read to produce an event (loop-avoidance: only a
/// Captain `WorkerSignal` / the named edit producer crosses back).
fn write_plan_artifacts(inner: &mut Inner, goal: &GoalId, plan: &Plan) {
    let Some(dir) = goal_plan_dir(inner, goal) else {
        tracing::warn!(goal = %goal.as_str(), "no repo for goal — cannot write plan artifacts");
        return;
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        tracing::warn!(goal = %goal.as_str(), error = %e, "plan dir create failed");
        return;
    }
    let mut wrote = false;
    match serde_json::to_string_pretty(plan) {
        Ok(json) => {
            if let Err(e) = std::fs::write(dir.join("plan.json"), json) {
                tracing::warn!(goal = %goal.as_str(), error = %e, "plan.json write failed");
            } else {
                wrote = true;
            }
        }
        Err(e) => tracing::warn!(error = %e, "plan.json serialize failed"),
    }
    let _ = std::fs::write(dir.join("plan.md"), render_plan_md(plan));
    // G5(live) — emit `PlanRevised` **after** the artifact write completes, so a folding client never
    // references an unreadable artifact. The structured plan rides the delta (the client renders md).
    if wrote {
        if let Ok(Some(project)) = inner.db.entity_project(&EntityRef::Goal(goal.clone())) {
            publish_domain(
                inner,
                &project,
                EventKind::PlanRevised {
                    goal: goal.clone(),
                    plan: plan.clone(),
                },
            );
        }
    }
}

/// Render `plan.md` — a deterministic function of the plan value (the only sync direction).
fn render_plan_md(plan: &Plan) -> String {
    let mut out = format!(
        "# Plan (v{})\n\n_Mode: {:?}_\n\n## Proposed beads\n",
        plan.version, plan.mode
    );
    for b in &plan.beads {
        out.push_str(&format!(
            "\n### {} (`{}`)\n\n{}\n\n**Acceptance:** {}\n",
            b.title, b.key, b.description, b.acceptance_criteria
        ));
        if !b.depends_on.is_empty() {
            out.push_str(&format!("\n_Depends on: {}_\n", b.depends_on.join(", ")));
        }
    }
    if !plan.decision_points.is_empty() {
        out.push_str("\n## Decision points\n");
        for d in &plan.decision_points {
            out.push_str(&format!("\n- **{}** — {}\n", d.question, d.detail));
        }
    }
    out
}

/// The co-planning **present**: the Captain finished synthesizing during the Plan phase — read +
/// parse the on-disk `plan.json` and emit [`EngineEvent::PlanSynthesized`]. A **malformed** plan.json
/// (the Captain produced unparseable output) is a **known typed state** — an `Escalation` condition on
/// the goal — never a fold panic and never a silently-hung Plan phase.
fn present_synthesized_plan<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    project: &ProjectId,
    goal: &GoalId,
    now_ms: u64,
) {
    let parsed = goal_plan_dir(inner, goal)
        .map(|d| d.join("plan.json"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Plan>(&s).ok());
    match parsed {
        Some(plan) => apply_engine_at(
            state,
            inner,
            project,
            EngineEvent::PlanSynthesized {
                goal: goal.clone(),
                plan,
                now_ms,
            },
            now_ms,
        ),
        None => {
            let key = fresh_key();
            let _ = apply_entity(
                state,
                inner,
                &key,
                &EntityCommand::EmitCondition {
                    project: project.clone(),
                    kind: ConditionKind::Escalation,
                    on: EntityRef::Goal(goal.clone()),
                    detail: Some("the Captain produced an unparseable plan.json".into()),
                    cause: None,
                },
                Some(project),
                now_ms,
            );
        }
    }
}

/// Auto-detect the planning **mode** (design spec §14 / 3b §2.2) from the goal's planning seed: an
/// empty seed → `Draft` (compose from scratch); a multi-line, structured seed reads as a pasted plan →
/// `Critique`; otherwise a single direction → `Extend`.
fn detect_plan_mode(seed: &str) -> orc_protocol::domain::PlanMode {
    use orc_protocol::domain::PlanMode;
    let trimmed = seed.trim();
    if trimmed.is_empty() {
        PlanMode::Draft
    } else if trimmed.lines().filter(|l| !l.trim().is_empty()).count() >= 3 {
        PlanMode::Critique
    } else {
        PlanMode::Extend
    }
}

/// The 3b **default-five** board roster — applied when a project configures no `[board] roster` (the
/// resolved roster defaults empty). Each member's persona stem resolves via `PersonaRef::Named`.
fn default_board() -> Vec<crate::config::BoardMember> {
    [
        ("Lead Architect", "lead-architect"),
        ("Principal Engineer A", "principal-eng"),
        ("Principal Engineer B", "principal-eng"),
        ("Security", "security"),
        ("Data", "data"),
    ]
    .into_iter()
    .map(|(name, persona)| crate::config::BoardMember {
        name: name.to_owned(),
        persona: persona.to_owned(),
    })
    .collect()
}

/// `LaunchRoster`: expand the co-planning board onto a goal. Resolve the project's roster (the 3b
/// default-five when unconfigured), admit `min(roster, budget)` under the **unified** worker cap,
/// launch each member as a `BoardMember` (`PersonaRef::Named` + the deliberation kickoff), surface
/// Capacity on the remainder, and feed back `BoardLaunched{count}` so the fold counts the live board
/// against the cap. Roster-as-config never enters the fold.
fn launch_roster<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    goal: &GoalId,
    now_ms: u64,
) {
    let Some(project) = inner
        .db
        .entity_project(&EntityRef::Goal(goal.clone()))
        .ok()
        .flatten()
    else {
        return;
    };
    let configured = inner.rosters.get(&project).cloned().unwrap_or_default();
    let roster = if configured.is_empty() {
        default_board()
    } else {
        configured
    };
    let harness = inner.engine.orch.project_harness(&project);
    let budget = inner.engine.orch.board_launch_budget(&project);
    let k = roster.len().min(budget);
    let on = EntityRef::Goal(goal.clone());
    // BF-2 — the goal's **dedicated `planning_seed`** is the board's planning input (distinct from its
    // display `name`): auto-detect the Draft/Extend/Critique mode from the seed and deliver the **full
    // seed** to each member at launch (Extend/Critique receive their input, not blind). A `None` seed is
    // the valid Draft state. The deleted `goal_name`-as-seed read no longer pollutes either field.
    let goal_name = inner.engine.orch.goal_name(goal).unwrap_or_default();
    let seed = inner.engine.orch.planning_seed(goal).unwrap_or_default();
    let seed_framing = match detect_plan_mode(&seed) {
        PlanMode::Draft => {
            "There is no prior plan or direction — compose one from scratch.".to_owned()
        }
        PlanMode::Extend => format!("Build on this direction (do not start from scratch):\n{seed}"),
        PlanMode::Critique => {
            format!("Critique this pasted plan from your discipline (do not re-author it):\n{seed}")
        }
    };
    // G5 — the scout's findings seed the board's planning input (the investigation becomes the
    // board's context); absent when no scout investigation was recorded (the board plans from the
    // seed alone).
    let investigation = read_goal_investigation(inner, goal);
    let investigation_framing = investigation
        .as_deref()
        .map(|ctx| format!("\n\n## Investigation context (from the Scout)\n{ctx}"))
        .unwrap_or_default();
    for member in roster.iter().take(k) {
        let kickoff = format!(
            "You are **{}** on the Architecture Board for this goal.\n\nGoal: {goal_name}\n\n\
             {seed_framing}{investigation_framing}\n\n\
             Deliberate from your discipline, post your position and one structured critique of the \
             others, then stop — the Captain reads the board's output and synthesizes the plan.",
            member.name
        );
        let label = format!("board member {} for goal {}", member.name, goal.as_str());
        let key = fresh_key();
        let _ = launch_run(
            state,
            inner,
            &key,
            harness,
            AgentRole::BoardMember,
            &on,
            &label,
            &PersonaRef::Named(member.persona.clone()),
            Some(&kickoff),
            now_ms,
        );
    }
    if k < roster.len() {
        // The roster exceeded the cap — the board converges over the admitted subset (FYI Capacity).
        let key = fresh_key();
        let _ = apply_entity(
            state,
            inner,
            &key,
            &EntityCommand::EmitCondition {
                project: project.clone(),
                kind: ConditionKind::Capacity,
                on: EntityRef::Project(project.clone()),
                detail: None,
                cause: None,
            },
            Some(&project),
            now_ms,
        );
    }
    // Tell the fold how many launched, so the unified cap measures the live board (and the present
    // can clear the count).
    apply_engine_at(
        state,
        inner,
        &project,
        EngineEvent::BoardLaunched {
            goal: goal.clone(),
            count: k,
            now_ms,
        },
        now_ms,
    );
    // Prompt the goal's **Captain** (provisioned at goal creation, inhabiting the goal) to synthesize:
    // it reads the board's deliberation + the scout's investigation context and authors `plan.json`
    // via the routed `bead_creation` hook (the hook's only consumer — `lifecycle-engine`). The
    // Captain's completion signal then crosses into the fold as `PlanSynthesized` (the present). If no
    // Captain is live (e.g. it died and continuity has not yet relaunched it), the board still
    // deliberates and the next synthesis prompt rides the relaunch.
    if let Some(captain) = captain_for_goal(inner, goal) {
        let bead_creation = inner
            .hooks
            .get(&project)
            .and_then(|h| h.bead_creation.clone());
        let brief = captain_synthesis_brief(investigation.as_deref(), bead_creation.as_ref());
        let key = fresh_key();
        let _ = deliver_prompt(state, inner, key.as_str(), &captain, &brief);
    }
}

/// `ReapBoard`: orphan-free teardown of a goal's live board members at the present (and on restart).
/// Identity lives at the edge — enumerate the goal's live `BoardMember` runs by their durable binding
/// and halt each pane (the fold tracks only a count).
fn reap_board<H: AgentHost>(state: &Arc<AppState<H>>, inner: &mut Inner, goal: &GoalId) {
    let on = EntityRef::Goal(goal.clone());
    let targets: Vec<RunId> = inner
        .panes
        .keys()
        .filter(|run| {
            matches!(
                inner.db.run_binding(run),
                Ok(Some(b)) if b.role == Some(AgentRole::BoardMember) && b.entity == on
            )
        })
        .cloned()
        .collect();
    for run in targets {
        if let Some(pane) = inner.panes.get(&run).cloned() {
            let _ = state.host.reap(&pane);
        }
        inner.panes.remove(&run);
    }
}

/// `DecomposePlan`: materialize the approved plan's bead graph at the edge — create one bead per
/// [`orc_protocol::domain::PlannedBead`] (carrying its **real** detail) capturing the store-minted
/// `BeadId`, then wire the dependency edges by resolving each plan-local `key` to its minted id
/// (decomposition is an edge expansion precisely because the id is minted store-side).
fn decompose_plan<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    goal: &GoalId,
    plan: &Plan,
    now_ms: u64,
) {
    let Some(project) = inner
        .db
        .entity_project(&EntityRef::Goal(goal.clone()))
        .ok()
        .flatten()
    else {
        return;
    };
    let mut key_to_id: HashMap<String, BeadId> = HashMap::new();
    for pb in &plan.beads {
        if let Some(id) = apply_create_bead(state, inner, &project, goal, pb, now_ms) {
            key_to_id.insert(pb.key.clone(), id);
        }
    }
    for pb in &plan.beads {
        let Some(bead) = key_to_id.get(&pb.key).cloned() else {
            continue;
        };
        for dep_key in &pb.depends_on {
            if let Some(dep) = key_to_id.get(dep_key).cloned() {
                let key = fresh_key();
                let _ = apply_entity(
                    state,
                    inner,
                    &key,
                    &EntityCommand::AddBeadDependency {
                        project: project.clone(),
                        bead: bead.clone(),
                        depends_on: dep,
                    },
                    Some(&project),
                    now_ms,
                );
            }
        }
    }
}

/// Create one bead through the transactional seam and **return its store-minted `BeadId`** (extracted
/// from the `BeadCreated` delta) — the tail mirrors [`apply_entity`] (broadcast + feed each activity
/// back into the fold) but surfaces the id the dependency wiring needs.
fn apply_create_bead<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    project: &ProjectId,
    goal: &GoalId,
    pb: &orc_protocol::domain::PlannedBead,
    now_ms: u64,
) -> Option<BeadId> {
    let key = fresh_key();
    let cmd = EntityCommand::CreateBead {
        project: project.clone(),
        goal: goal.clone(),
        title: pb.title.clone(),
        description: pb.description.clone(),
        acceptance_criteria: pb.acceptance_criteria.clone(),
    };
    let applied = inner.db.apply_command(&key, &cmd).ok()?;
    let bead_id = applied.deltas.iter().find_map(|d| match &d.event {
        EventKind::BeadCreated { bead, .. } => Some(bead.clone()),
        _ => None,
    });
    let events: Vec<EventKind> = applied.deltas.iter().map(|d| d.event.clone()).collect();
    broadcast(inner, applied.deltas);
    for event in events {
        apply_engine_at(
            state,
            inner,
            project,
            EngineEvent::Activity {
                project: project.clone(),
                event,
                now_ms,
            },
            now_ms,
        );
    }
    bead_id
}

/// The wire producer of [`EngineEvent::Resume`]: a human answer to an open QUESTION (or a cleared
/// BLOCKED) — the fold delivers it down-channel, resolves the condition, and resumes the worker so
/// the loop **closes**. Rejected when no live run inhabits the entity (nothing to resume).
fn provide_answer<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    on: &EntityRef,
    text: &str,
    now_ms: u64,
) -> CommandOutcome {
    let Some(run) = inner.db.entity_run(on).ok().flatten() else {
        return rejected_str(format!("no live run inhabits {on:?}"));
    };
    let project = inner
        .db
        .entity_project(on)
        .ok()
        .flatten()
        .unwrap_or_else(system_project);
    apply_engine_at(
        state,
        inner,
        &project,
        EngineEvent::Resume {
            run,
            on: on.clone(),
            text: text.to_owned(),
            now_ms,
        },
        now_ms,
    );
    CommandOutcome::Applied
}

/// Apply an entity-lifecycle command through the transactional store seam, broadcast its committed
/// deltas, and feed each resulting activity event **back** into the fold so its read model advances
/// (closing the orchestration loop). One function, two callers: the client's entity commands and the
/// fold-emitted ones.
fn apply_entity<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    key: &IdempotencyKey,
    cmd: &EntityCommand,
    scope: Option<&ProjectId>,
    now_ms: u64,
) -> CommandOutcome {
    let applied = match inner.db.apply_command(key, cmd) {
        Ok(applied) => applied,
        Err(e) => return rejected_str(e.to_string()),
    };
    let outcome = applied.outcome.clone();
    let events: Vec<EventKind> = applied.deltas.iter().map(|d| d.event.clone()).collect();
    broadcast(inner, applied.deltas);
    // G10 — persist the goal-outcome record at completion (the `GoalComplete` FYI signals delivery),
    // capturing a point-in-time `final_cost` snapshot for the §13 Goal History (the goal's runs may
    // later be reaped, so a live `Cost{Goal}` MAY diverge — History reports the snapshot).
    for event in &events {
        if let EventKind::ConditionEmitted {
            kind: ConditionKind::GoalComplete,
            on: EntityRef::Goal(goal),
            ..
        } = event
        {
            if let Ok(Some(project)) = inner.db.entity_project(&EntityRef::Goal(goal.clone())) {
                let final_cost = inner
                    .db
                    .cost_rollup_figure(&EntityRef::Goal(goal.clone()), None)
                    .unwrap_or(CostFigure::Unavailable);
                let _ = inner.db.record_goal_outcome(
                    goal,
                    &project,
                    GoalResult::Delivered,
                    true,
                    None,
                    &final_cost,
                );
            }
        }
    }
    for event in events {
        // A just-created project gets its config resolved immediately (the first seed point; the
        // other is daemon boot) — the resolution's `ProjectConfigResolved` follows `ProjectCreated`
        // in the total order, so replay is safe by construction.
        if let EventKind::ProjectCreated { project, .. } = &event {
            let project = project.clone();
            // Feed the creation into the fold FIRST so the project exists in its read model…
            apply_engine_at(
                state,
                inner,
                &project,
                EngineEvent::Activity {
                    project: project.clone(),
                    event: event.clone(),
                    now_ms,
                },
                now_ms,
            );
            // …then resolve + seed its config.
            resolve_project_config(inner, &project);
            continue;
        }
        // The activity's project scope: the command names it (all but CreateProject), a creation
        // event carries its minted id, else the caller's scope (the emitting run's project).
        let project = cmd
            .project()
            .cloned()
            .or_else(|| event_project(&event))
            .or_else(|| scope.cloned())
            .unwrap_or_else(system_project);
        apply_engine_at(
            state,
            inner,
            &project,
            EngineEvent::Activity {
                project: project.clone(),
                event,
                now_ms,
            },
            now_ms,
        );
    }
    outcome
}

/// The project a creation event names (the minted id rides the event). Exhaustive (no catch-all).
fn event_project(event: &EventKind) -> Option<ProjectId> {
    match event {
        EventKind::ProjectCreated { project, .. }
        | EventKind::ProjectConfigResolved { project, .. }
        | EventKind::GoalCreated { project, .. }
        | EventKind::BeadCreated { project, .. } => Some(project.clone()),
        EventKind::DaemonReady { .. }
        | EventKind::AgentSpawned { .. }
        | EventKind::AgentOutput { .. }
        | EventKind::AgentRunStateChanged { .. }
        | EventKind::AgentAwaitingInput { .. }
        | EventKind::AgentRespawned { .. }
        | EventKind::AgentReaped { .. }
        | EventKind::GoalPhaseSet { .. }
        | EventKind::BeadDependencyAdded { .. }
        | EventKind::BeadAssigned { .. }
        | EventKind::BeadStatusSet { .. }
        | EventKind::ConditionEmitted { .. }
        | EventKind::ConditionResolved { .. }
        | EventKind::GateWithheld { .. }
        | EventKind::GateReleased { .. }
        // The UI read-projection deltas are emitted directly with a known project scope (never routed
        // through the entity-command re-feed), so they need no creation-event project resolution here.
        | EventKind::CostUpdated { .. }
        | EventKind::PlanRevised { .. }
        | EventKind::ReviewVerdictReached { .. } => None,
    }
}

/// Execute a fold-emitted git-topology op against the **real** project repository, feeding the
/// outcome back into the fold (`Merge`/`Rebased`, stamped with `now_ms`).
///
/// The repo location is resolved off the **typed class discriminant** (`Db::project_git` yields
/// `None` for `kind='system'`), so the executor is **never invoked** for the system project — the
/// schema-enforced exemption, not a magic-id comparison. Provisioning records the resolved bead
/// identity on the bead row; merge/rebase read the **record**. A failed op leaves the typed state
/// untouched (unprovisioned / unmerged): nothing is fabricated, the bead's worker is still
/// supervised, and the merge-intent journal + boot reconcile recover an interrupted merge.
fn apply_git<H: AgentHost>(state: &Arc<AppState<H>>, inner: &mut Inner, op: GitOp, now_ms: u64) {
    let project = op.project().clone();
    let Ok(Some(loc)) = inner.db.project_git(&project) else {
        return; // system project (typed exemption) or unknown — never executed
    };
    let git = orc_store::GitTopology::open(&loc.repo_path);
    match orc_store::execute_git_op(&mut inner.db, &git, &loc, &op) {
        Ok(Some(feedback)) => {
            let event = match feedback {
                orc_store::GitFeedback::Merge { bead, outcome } => EngineEvent::Merge {
                    bead,
                    outcome,
                    now_ms,
                },
                orc_store::GitFeedback::Rebased { bead, ok } => {
                    EngineEvent::Rebased { bead, ok, now_ms }
                }
            };
            apply_engine_at(state, inner, &project, event, now_ms);
        }
        Ok(None) => {} // a provisioning op: its outcome IS the recorded identity
        Err(_) => {}   // typed state untouched; recovery is the journal/reconcile path
    }
}

/// Produce the fold input for one observed [`DomainSignal`] — **the live producer of the
/// agent-observed non-liveness fold inputs** (`Worker` here since 3a; `Reviewed` closed by this
/// function — the deployed gap where a review round could never close).
///
/// The reviewer arm is **round-bound and idempotent**: the round is joined from the run's
/// **spawn-time binding** in the store (never the agent echoing one); a verdict whose bound round
/// has gone stale (≠ the authoritative `bead_review` column) is dropped **and logged** here (the
/// fold's read-model guard double-checks); and the durable **one-verdict-per-run claim** is taken
/// *before* the fold applies, so a transcript re-read across a restart re-produces nothing.
fn produce_domain_signal<H: AgentHost>(
    state: &Arc<AppState<H>>,
    inner: &mut Inner,
    project: &ProjectId,
    run_id: &RunId,
    signal: DomainSignal,
    now_ms: u64,
) {
    let Ok(Some(on)) = inner.db.run_entity(run_id) else {
        return; // an unbound run has no entity to fold against
    };
    // The **role** that inhabits the entity (from the run's durable binding) — it disambiguates the
    // four roles that fold through the goal tier (Scout/board/reviewer/Captain): the goal's `run` binds
    // only for the Captain, and the Scout's completion advances Investigate → Plan. A NULL role
    // (pre-v6 binding) is left conservative — `Engineer` neither binds the goal nor advances the rail.
    let role = inner
        .db
        .run_binding(run_id)
        .ok()
        .flatten()
        .and_then(|b| b.role)
        .unwrap_or(AgentRole::Engineer);
    match signal {
        DomainSignal::Worker(signal) => {
            // 3b — the co-planning **present**: when the Captain (the goal-orchestrator agent
            // inhabiting the goal) finishes synthesizing during the Plan phase, its plan crosses into
            // the fold as `PlanSynthesized` — phase-gated AT THE EDGE (where `goal_phase` + the role
            // binding live), NOT via a new `DomainSignal` arm. Every other worker signal folds as
            // today. Runs behind the durable signal cursor, so it folds once across a restart.
            if let (EntityRef::Goal(goal), WorkerSignal::NeedsReview | WorkerSignal::Completed) =
                (&on, &signal)
            {
                let in_plan = inner.engine.orch.goal_phase(goal) == Some(LifecyclePhase::Plan);
                if role == AgentRole::Captain && in_plan {
                    // Bind the goal's authoritative run to this Captain (C1, by role) — the synthesis
                    // signal is edge-intercepted here and never folds through `goal_signal`, so this is
                    // where the live Captain's `goal.run` is bound, so `execute_delivery` later drives
                    // it. (Continuity's reconcile rebinds it on restart.)
                    inner.engine.orch.set_goal_run(goal, run_id.clone());
                    present_synthesized_plan(state, inner, project, goal, now_ms);
                    return;
                }
            }
            apply_engine_at(
                state,
                inner,
                project,
                EngineEvent::Worker {
                    run: run_id.clone(),
                    role,
                    on,
                    signal,
                    now_ms,
                },
                now_ms,
            )
        }
        DomainSignal::ReviewerVerdict(verdict) => {
            // Join run → the round bound at spawn. A verdict from a run with no bound round has no
            // review to close — never fabricate one. Both tiers bind: a bead reviewer to
            // `bead_review.round`, a goal reviewer to `goal_review.round` (the goal-tier path that
            // was dead — warn-dropped on a NULL bound round — until M2 bound `(Reviewer, Goal)`).
            let Ok(Some(bound)) = inner.db.bound_round(run_id) else {
                tracing::warn!(run = %run_id, "reviewer verdict from a run with no bound round — dropped");
                return;
            };
            // Drop + log a stale verdict (the authoritative column advanced past the bound round) —
            // at BOTH tiers (bead and goal).
            let current = match &on {
                EntityRef::Bead(bead) => inner.db.review_round(bead).ok().flatten(),
                EntityRef::Goal(goal) => inner.db.goal_review_round(goal).ok().flatten(),
                EntityRef::Workspace(_) | EntityRef::Project(_) => None,
            };
            if matches!(&on, EntityRef::Bead(_) | EntityRef::Goal(_)) && current != Some(bound) {
                tracing::warn!(
                    run = %run_id, ?on, bound, ?current,
                    "stale reviewer verdict (bound round ≠ authoritative round) — dropped"
                );
                return;
            }
            // One verdict per reviewer run, durably: claim before applying so a transcript re-read
            // (same process or across a restart) can never double-apply.
            match inner.db.claim_reviewer_verdict(run_id) {
                Ok(true) => {}
                Ok(false) => return, // already produced — idempotent re-read
                Err(e) => {
                    tracing::warn!(run = %run_id, error = %e, "verdict claim failed — not produced");
                    return;
                }
            }
            // G13 — lift the verdict to the wire (the Session "Changes requested · round N" line),
            // distinct from its folded mechanical consequence (ff-merge / feedback / escalation).
            publish_domain(
                inner,
                project,
                EventKind::ReviewVerdictReached {
                    on: on.clone(),
                    verdict: verdict.clone(),
                    round: bound,
                },
            );
            apply_engine_at(
                state,
                inner,
                project,
                EngineEvent::Reviewed {
                    run: run_id.clone(),
                    on,
                    verdict,
                    round: bound,
                    now_ms,
                },
                now_ms,
            );
        }
    }
}

/// Supervise one agent: stream its output and fold its liveness facts through the `HealthPolicy` until
/// it dies or is reaped. Re-reads the run's current pane each tick so respawn/reap are followed.
async fn supervise_pane<H: AgentHost>(state: Arc<AppState<H>>, run_id: RunId) {
    // The marker-stream consumption cursor: how many domain signals this loop has already fed to
    // the fold. Each NEW marker line folds exactly once — a repeated identical signal (an engineer
    // re-signalling NeedsReview after addressing feedback) is a new line, never a suppressed "no
    // change". The cursor is loaded from the **durable** per-run cursor so a transcript re-read
    // **across a restart** re-folds nothing (a worker `NeedsReview` would otherwise re-enter review
    // + re-launch a reviewer; the one-verdict-per-run claim only covered verdicts).
    let mut consumed_signals: usize = {
        let inner = state.inner.lock().await;
        inner.db.signal_cursor(&run_id).unwrap_or(0)
    };
    let mut ticker = tokio::time::interval(Duration::from_millis(100));
    let start = tokio::time::Instant::now();
    loop {
        ticker.tick().await;
        let now_ms = start.elapsed().as_millis() as u64;
        let pane = { state.inner.lock().await.panes.get(&run_id).cloned() };
        let Some(pane) = pane else { break };

        // The raw terminal stream (BF-4): tail the durable `pipe-pane <run>.log` (SGR/CSI intact) on a
        // per-run byte offset + UTF-8 carry buffer. The capture-pane → AgentOutput snapshot broadcast
        // is deleted (direct cutover); `capture-pane` remains only the classification source, read
        // independently inside `liveness()` below.
        {
            let mut inner = state.inner.lock().await;
            tail_output(&state, &mut inner, &run_id);
        }

        let fact = state
            .host
            .liveness(&pane)
            .unwrap_or(LivenessFact::Heartbeat);
        // The domain channel: the one structured marker stream (distinct from liveness), consumed
        // in order behind the cursor.
        let signals = state.host.domain_signals(&pane).unwrap_or_default();
        let mut inner = state.inner.lock().await;
        let project = inner.db.run_project(&run_id).unwrap_or(system_project());
        apply_engine_at(
            &state,
            &mut inner,
            &project,
            EngineEvent::Liveness {
                run: run_id.clone(),
                fact,
                now_ms,
            },
            now_ms,
        );
        for signal in signals.iter().skip(consumed_signals).cloned() {
            produce_domain_signal(&state, &mut inner, &project, &run_id, signal, now_ms);
        }
        if signals.len() > consumed_signals {
            consumed_signals = signals.len();
            // Persist the cursor so a restart resumes here — the transcript re-read folds nothing.
            let _ = inner.db.set_signal_cursor(&run_id, consumed_signals);
        }
        // 3c — ingest the harness's per-turn cost telemetry (off the SAME transcript; cost opens no
        // second reader) and **govern the budget**. Each turn is persisted idempotently (the per-turn
        // PK absorbs a transcript re-read across a restart — no double-count), so we can re-offer the
        // whole stream every tick. Re-evaluate budgets only when a NEW turn landed.
        let costs = state.host.costs(&pane).unwrap_or_default();
        let mut newly_ingested = false;
        for (turn_index, figure) in costs.iter().enumerate() {
            if inner
                .db
                .insert_cost_turn(&run_id, turn_index as u32, figure)
                .unwrap_or(false)
            {
                newly_ingested = true;
            }
        }
        if newly_ingested {
            govern_budget(&state, &mut inner, &project, now_ms);
            // G2 — move the live cost meter at the bounded ~10s cadence (never per-token).
            emit_cost_updates(&mut inner, &run_id, &project);
        }
        // A Dead worker escalates through the orchestration safety net (worktree preserved).
        if matches!(inner.engine.run_state(&run_id), Some(RunState::Dead)) {
            if let Ok(Some(on)) = inner.db.run_entity(&run_id) {
                // 3b — an ephemeral **board member** that dies mid-deliberation is **excluded**, not
                // escalated: the edge forks it into `BoardMemberEnded` (a pure cap decrement) so the
                // Captain synthesizes from the survivors and the Plan phase never hangs. Every other
                // role stays on the role-blind `AgentDead` escalation path (the safety-net chokepoint
                // is never branched on role).
                let role = inner
                    .db
                    .run_binding(&run_id)
                    .ok()
                    .flatten()
                    .and_then(|b| b.role);
                match (role, &on) {
                    (Some(AgentRole::BoardMember), EntityRef::Goal(goal)) => apply_engine_at(
                        &state,
                        &mut inner,
                        &project,
                        EngineEvent::BoardMemberEnded {
                            goal: goal.clone(),
                            now_ms,
                        },
                        now_ms,
                    ),
                    _ => apply_engine_at(
                        &state,
                        &mut inner,
                        &project,
                        EngineEvent::AgentDead {
                            run: run_id.clone(),
                            on,
                            now_ms,
                        },
                        now_ms,
                    ),
                }
            }
            break;
        }
    }
}

#[cfg(test)]
mod budget_reeval_tests {
    //! The **budget re-evaluation pass** (3c, G3) under a virtualized clock — the directly-callable
    //! logic, called after advancing a `FixedClock` (no tokio interval, no sleeps). Real store/cost; a
    //! stub host (the pass touches no panes — it folds spend verdicts into conditions only).

    use super::*;
    use orc_protocol::domain::{CostFigure, WorkspaceId};
    use orc_store::FixedClock;

    /// A no-op [`AgentHost`] — the budget re-eval pass emits no launches/respawns/reaps (it folds
    /// `BudgetExceeded`/`BudgetCleared` into conditions), so every method returns a benign default.
    struct StubHost;
    impl AgentHost for StubHost {
        fn launch(&self, _: &LaunchRequest) -> Result<String> {
            Ok("pane-stub".into())
        }
        fn observe(&self, _: &str) -> Result<Option<AgentObservation>> {
            Ok(None)
        }
        fn liveness(&self, _: &str) -> Result<LivenessFact> {
            Ok(LivenessFact::Heartbeat)
        }
        fn domain_signals(&self, _: &str) -> Result<Vec<DomainSignal>> {
            Ok(vec![])
        }
        fn costs(&self, _: &str) -> Result<Vec<CostFigure>> {
            Ok(vec![])
        }
        fn capture(&self, _: &str) -> Result<String> {
            Ok(String::new())
        }
        fn read_output_tail(&self, _: &str, from: u64) -> Result<(Vec<u8>, u64)> {
            Ok((Vec::new(), from))
        }
        fn is_alive(&self, _: &str) -> Result<bool> {
            Ok(true)
        }
        fn send_prompt(&self, _: &str, _: &str) -> Result<()> {
            Ok(())
        }
        fn answer_prompt(&self, _: &str, _: &PromptAnswer) -> Result<()> {
            Ok(())
        }
        fn respawn(&self, _: &str, _: &LaunchKnobs) -> Result<String> {
            Ok("pane-stub".into())
        }
        fn reap(&self, _: &str) -> Result<()> {
            Ok(())
        }
        fn reconcile(&self) -> Result<Vec<ReconciledAgent>> {
            Ok(vec![])
        }
    }

    /// A state over a `FixedClock`-backed in-memory store, with one project in `ws` that has accrued
    /// `spend_usd` this (virtual) month and a workspace monthly cap of `cap`. Returns the state, the
    /// project, and the clock (to advance across a month boundary).
    fn state_with_spend(
        spend_usd: f64,
        cap: f64,
    ) -> (Arc<AppState<StubHost>>, ProjectId, WorkspaceId, FixedClock) {
        let clock = FixedClock::at(1_750_000_000_000); // an arbitrary in-month instant
        let mut db = Db::open_in_memory_with_clock(Box::new(clock.clone())).unwrap();
        let ws = WorkspaceId::new("ws-system");
        let project = ProjectId::new(SYSTEM_PROJECT_ID);
        // Bind a run to the project and accrue this-month spend (stamped from the FixedClock).
        let run = RunId::new("r-budget");
        db.apply_spawn(
            &IdempotencyKey::new("k-spawn"),
            &run,
            &EntityRef::Project(project.clone()),
            AgentRole::Engineer,
            Harness::Fake,
        )
        .unwrap();
        db.insert_cost_turn(
            &run,
            0,
            &CostFigure::Known {
                cost_usd: spend_usd,
                tokens: 100,
            },
        )
        .unwrap();
        let mut budgets = HashMap::new();
        budgets.insert(
            project.clone(),
            orc_protocol::domain::BudgetConfig {
                workspace_monthly_cap_usd: Some(cap),
                project_cap_usd: None,
                alert_threshold: None,
            },
        );
        let state = Arc::new(AppState {
            auth: AuthConfig::new("t".to_owned()),
            host: StubHost,
            version: "test".into(),
            inner: Mutex::new(Inner {
                db,
                engine: EngineState::default(),
                panes: HashMap::new(),
                hub: Hub::new(),
                output_seq: HashMap::new(),
                output_offset: HashMap::new(),
                output_carry: HashMap::new(),
                config_root: None,
                launch_configs: HashMap::new(),
                rosters: HashMap::new(),
                budgets,
                orch_configs: HashMap::new(),
                last_cost_emit_ms: HashMap::new(),
                hooks: HashMap::new(),
            }),
        });
        (state, project, ws, clock)
    }

    #[tokio::test]
    async fn a_month_roll_un_pauses_an_idle_fleet_with_no_new_spend() {
        // Spend over the workspace cap this month → the circuit-breaker pauses the workspace scope.
        let (state, project, ws, clock) = state_with_spend(150.0, 100.0);
        let on = EntityRef::Workspace(ws.clone());
        {
            let mut inner = state.inner.lock().await;
            govern_budget(&state, &mut inner, &project, 0);
            assert!(
                inner.engine.orch.budget_scope_open(&on),
                "over-cap this month opens the budget escalation"
            );
        }
        // Roll past the UTC month boundary with NO new telemetry; the re-eval pass recomputes
        // current-month spend (now 0, the prior turn is last month) under the cap and clears it.
        clock.advance(40 * 86_400_000);
        {
            let mut inner = state.inner.lock().await;
            reevaluate_budgets(&state, &mut inner, 0);
            assert!(
                !inner.engine.orch.budget_scope_open(&on),
                "a month roll un-pauses the idle fleet with no new spend"
            );
            // Idempotent: a second pass over the now-clear scope emits nothing / changes nothing.
            reevaluate_budgets(&state, &mut inner, 0);
            assert!(!inner.engine.orch.budget_scope_open(&on));
        }
    }

    #[tokio::test]
    async fn a_raised_cap_un_pauses_on_the_next_pass() {
        let (state, project, ws, _clock) = state_with_spend(150.0, 100.0);
        let on = EntityRef::Workspace(ws.clone());
        {
            let mut inner = state.inner.lock().await;
            govern_budget(&state, &mut inner, &project, 0);
            assert!(inner.engine.orch.budget_scope_open(&on));
            // Raise the cap above the (same-month) spend; the next pass clears the pause — no month
            // roll, no new spend.
            inner
                .budgets
                .get_mut(&project)
                .unwrap()
                .workspace_monthly_cap_usd = Some(500.0);
            reevaluate_budgets(&state, &mut inner, 0);
            assert!(
                !inner.engine.orch.budget_scope_open(&on),
                "a raised cap un-pauses on the next re-evaluation pass"
            );
        }
    }

    #[tokio::test]
    async fn the_pass_is_idempotent_when_nothing_is_paused_or_still_over() {
        // Under cap from the start: no escalation opens, and the pass is a no-op.
        let (state, _project, ws, _clock) = state_with_spend(10.0, 100.0);
        let on = EntityRef::Workspace(ws.clone());
        let mut inner = state.inner.lock().await;
        reevaluate_budgets(&state, &mut inner, 0);
        assert!(!inner.engine.orch.budget_scope_open(&on));
        // Still-over: the escalation stays open (no spurious clear).
        let (state2, project2, ws2, _c2) = state_with_spend(150.0, 100.0);
        let on2 = EntityRef::Workspace(ws2);
        let mut inner2 = state2.inner.lock().await;
        govern_budget(&state2, &mut inner2, &project2, 0);
        assert!(inner2.engine.orch.budget_scope_open(&on2));
        reevaluate_budgets(&state2, &mut inner2, 0);
        assert!(
            inner2.engine.orch.budget_scope_open(&on2),
            "still over cap → the pause stays (no spurious BudgetCleared)"
        );
    }

    /// The count of open `BudgetAlert` rows for a project (via the Inbox projection — `BudgetAlert`
    /// routes `InboxNotice`, so it surfaces there but never counts toward needs-you).
    fn open_alerts(inner: &Inner, project: &ProjectId) -> usize {
        inner
            .db
            .inbox_entries(project)
            .unwrap()
            .iter()
            .filter(|e| e.condition.kind == ConditionKind::BudgetAlert)
            .count()
    }

    #[tokio::test]
    async fn budget_alert_surfaces_once_is_non_pausing_and_never_inflates_needs_you() {
        // Spend in the alerting band: 85 of a 100 cap with an 80% threshold (above 80, below 100).
        let (state, project, ws, _clock) = state_with_spend(85.0, 100.0);
        let on = EntityRef::Workspace(ws.clone());
        let mut inner = state.inner.lock().await;
        inner.budgets.get_mut(&project).unwrap().alert_threshold = Some(0.8);

        govern_budget(&state, &mut inner, &project, 0);
        assert!(
            inner
                .db
                .condition_open(&project, ConditionKind::BudgetAlert, &on)
                .unwrap(),
            "the alerting band raises a BudgetAlert"
        );
        assert!(
            !inner.engine.orch.budget_scope_open(&on),
            "BudgetAlert is non-pausing (the circuit-breaker keys only on Escalation)"
        );
        assert_eq!(
            inner.db.needs_you(&project).unwrap(),
            0,
            "an InboxNotice never inflates the needs-you count"
        );
        let inbox = inner.db.inbox_entries(&project).unwrap();
        assert!(
            inbox
                .iter()
                .any(|e| e.condition.kind == ConditionKind::BudgetAlert && !e.needs_you),
            "the BudgetAlert surfaces in the Inbox as a non-needs-you notice carrying its cause"
        );
        assert_eq!(open_alerts(&inner, &project), 1);
        // A second pass with unchanged spend does NOT re-emit (open-guarded; no per-tick flapping).
        govern_budget(&state, &mut inner, &project, 0);
        assert_eq!(
            open_alerts(&inner, &project),
            1,
            "emitted at most once while open"
        );
    }

    #[tokio::test]
    async fn budget_alert_escalates_through_then_clears() {
        // Cross the soft threshold (85 of 100, threshold 0.8) → one BudgetAlert, no pause.
        let (state, project, ws, _clock) = state_with_spend(85.0, 100.0);
        let on = EntityRef::Workspace(ws.clone());
        let mut inner = state.inner.lock().await;
        inner.budgets.get_mut(&project).unwrap().alert_threshold = Some(0.8);
        govern_budget(&state, &mut inner, &project, 0);
        assert_eq!(open_alerts(&inner, &project), 1);
        assert!(!inner.engine.orch.budget_scope_open(&on));

        // Cross the HARD cap (lower the cap to 80 → 85 > 80 = Exceeded): the alert RESOLVES (it must
        // not strand) and the pausing Escalation takes over.
        inner
            .budgets
            .get_mut(&project)
            .unwrap()
            .workspace_monthly_cap_usd = Some(80.0);
        govern_budget(&state, &mut inner, &project, 0);
        assert_eq!(
            open_alerts(&inner, &project),
            0,
            "a hard-cap crossing resolves the soft alert (never stranded)"
        );
        assert!(
            inner.engine.orch.budget_scope_open(&on),
            "the pausing Escalation now holds dispatch"
        );

        // Drop back under everything (raise the cap to 1000): un-pause, and NO alert lingers.
        inner
            .budgets
            .get_mut(&project)
            .unwrap()
            .workspace_monthly_cap_usd = Some(1000.0);
        govern_budget(&state, &mut inner, &project, 0);
        assert!(
            !inner.engine.orch.budget_scope_open(&on),
            "spend back under cap un-pauses"
        );
        assert_eq!(
            open_alerts(&inner, &project),
            0,
            "no alert below the threshold"
        );
    }
}
