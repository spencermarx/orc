//! The agent launch path — the **single route** every harness uses (§5.2).
//!
//! A real CLI (`claude`, `codex`, …) and the deterministic `fake-agent` are launched the same way:
//! into a tmux pane via [`TmuxServer::spawn_pane`], with identity stamped into the pane's `@orc_*`
//! cache. There is one code path under test, not a test fork — so the transport tests cannot tell a
//! `fake-agent` from a real CLI at the pane boundary.

use anyhow::Result;

use orc_protocol::domain::{AgentRole, Harness, RunId};

use crate::tmux::TmuxServer;

/// Everything needed to launch one agent run.
#[derive(Debug, Clone)]
pub struct AgentLaunch {
    pub run_id: RunId,
    pub role: AgentRole,
    pub harness: Harness,
    /// The program (a real CLI, or the `fake-agent` binary).
    pub program: String,
    pub args: Vec<String>,
}

/// Launch an agent into a fresh pane via the one shared adapter path. Returns the tmux `pane_id`.
pub fn launch(server: &TmuxServer, spec: &AgentLaunch) -> Result<String> {
    let args: Vec<&str> = spec.args.iter().map(String::as_str).collect();
    server.spawn_pane(
        spec.run_id.as_str(),
        spec.role.label(),
        harness_token(spec.harness),
        &spec.program,
        &args,
    )
}

/// The stable token written to `@orc_harness` for a harness.
pub fn harness_token(harness: Harness) -> &'static str {
    match harness {
        Harness::Claude => "claude",
        Harness::OpenCode => "opencode",
        Harness::Codex => "codex",
        Harness::Gemini => "gemini",
        Harness::Fake => "fake",
    }
}
