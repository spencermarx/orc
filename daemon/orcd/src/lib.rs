//! `orcd` — the daemon composition root.
//!
//! Wires the WS server ([`orc_api`]) to the tmux supervisor ([`orc_supervisor`]) by implementing the
//! [`AgentHost`] port, and boots from the environment. This is where effects meet the transport;
//! the engine stays a pure fold and `api` stays free of process/tmux deps.

use std::path::PathBuf;

use anyhow::{Context, Result};

use orc_api::{serve, AgentHost, LaunchRequest, RunningServer, ServeConfig};
use orc_protocol::domain::{PromptAnswer, RunId};
use orc_store::Db;
use orc_supervisor::{launch, AgentLaunch, TmuxServer};

/// A tmux-backed [`AgentHost`]: launches `fake-agent` (or, later, a real CLI) into a pane and
/// observes it through tmux.
pub struct TmuxAgentHost {
    tmux: TmuxServer,
    agent_bin: PathBuf,
}

impl TmuxAgentHost {
    pub fn new(tmux: TmuxServer, agent_bin: PathBuf) -> Self {
        Self { tmux, agent_bin }
    }
}

impl AgentHost for TmuxAgentHost {
    fn launch(&self, req: &LaunchRequest) -> Result<String> {
        // Phase 1 §1: the host launches its configured binary (the `fake-agent` in tests); §4 sources
        // the per-harness argv from the adapter. The requested harness/role flow into the spawn event.
        let spec = AgentLaunch {
            run_id: RunId::new(&req.run_id),
            role: req.role,
            harness: req.harness,
            program: self.agent_bin.to_string_lossy().into_owned(),
            args: vec!["--label".into(), req.label.clone()],
        };
        launch(&self.tmux, &spec)
    }

    fn capture(&self, pane_id: &str) -> Result<String> {
        self.tmux.capture_pane(pane_id)
    }

    fn is_alive(&self, pane_id: &str) -> Result<bool> {
        Ok(!self.tmux.pane_is_dead(pane_id)?)
    }

    fn send_prompt(&self, pane_id: &str, text: &str) -> Result<()> {
        // First cut: literal text + a separate submit key. The disciplined named-buffer bracketed
        // paste + readiness gate + single-writer queue is the agent-write-path capability (§6).
        self.tmux.send_text(pane_id, text)?;
        self.tmux.send_enter(pane_id)
    }

    fn answer_prompt(&self, pane_id: &str, answer: &PromptAnswer) -> Result<()> {
        // First cut: a direct answer→keystroke mapping. The recorded-grammar mapping with
        // post-answer verification and fail-safe-to-human is the write-path capability (§6).
        match answer {
            PromptAnswer::Approve => self.tmux.send_text(pane_id, "y")?,
            PromptAnswer::Deny => self.tmux.send_text(pane_id, "n")?,
            PromptAnswer::Choice { index } => {
                self.tmux.send_text(pane_id, &(index + 1).to_string())?
            }
            PromptAnswer::Text { text } => self.tmux.send_text(pane_id, text)?,
        }
        self.tmux.send_enter(pane_id)
    }

    fn reap(&self, pane_id: &str) -> Result<()> {
        self.tmux.kill_pane(pane_id)
    }

    fn reconcile(&self) -> Result<Vec<(String, bool)>> {
        // The daemon owns its private tmux server: ensure it is up (idempotent — a no-op on restart,
        // where the holder + live agent panes already exist) before sweeping the fleet.
        self.tmux.ensure_started()?;
        Ok(self
            .tmux
            .agent_panes()?
            .into_iter()
            .filter_map(|p| p.run_id.map(|r| (r, p.dead)))
            .collect())
    }
}

/// Daemon configuration, resolved from the environment.
#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub port: u16,
    pub token: String,
    pub tmux_socket: String,
    pub agent_bin: PathBuf,
    pub db_path: PathBuf,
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
    );
    serve(
        ServeConfig {
            token: config.token,
            db,
            version: env!("CARGO_PKG_VERSION").into(),
        },
        host,
        config.port,
    )
    .await
}

/// Boot from environment variables (`ORC_PORT`, `ORC_TOKEN`, `ORC_TMUX_SOCKET`,
/// `ORC_FAKE_AGENT_BIN`, `ORC_DB_PATH`).
pub async fn run_from_env() -> Result<RunningServer> {
    run(DaemonConfig::from_env()).await
}
