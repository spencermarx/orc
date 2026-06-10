//! The agent launch path — the **single route** every harness uses (§5.2).
//!
//! A real CLI (`claude`, `codex`, …) and the deterministic `fake-agent` are launched the same way:
//! interactively into a tmux pane via [`TmuxServer::spawn_pane`], in the agent's **git worktree**
//! (cwd), with identity stamped into the pane's `@orc_*` cache. The program/argv are sourced from the
//! harness [`adapter`](crate::adapter) — never headless (`-p`). There is one code path under test, so
//! the transport tests cannot tell a `fake-agent` from a real CLI at the pane boundary.

use std::path::PathBuf;

use anyhow::Result;

use orc_protocol::domain::{AgentRole, Harness, RunId};

use crate::adapter::{AdapterLaunch, HarnessAdapter};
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
    /// The agent's git worktree — the spawn working directory (an interactive agent runs *in* its
    /// worktree). `None` falls back to the holder's cwd (used by tests with no worktree).
    pub cwd: Option<PathBuf>,
}

impl AgentLaunch {
    /// Build an interactive launch by sourcing the program/argv from the harness adapter (§3): the
    /// persona (system prompt) and minted session id are carried where the harness supports them, and
    /// the worktree becomes the spawn cwd. Never `-p`.
    pub fn interactive(
        adapter: &dyn HarnessAdapter,
        run_id: RunId,
        role: AgentRole,
        spec: &AdapterLaunch,
    ) -> AgentLaunch {
        let cmd = adapter.spawn_command(spec);
        AgentLaunch {
            run_id,
            role,
            harness: adapter.harness(),
            program: cmd.program,
            args: cmd.args,
            cwd: spec.worktree.map(|p| p.to_path_buf()),
        }
    }
}

/// Launch an agent into a fresh pane via the one shared adapter path. Returns the tmux `pane_id`.
pub fn launch(server: &TmuxServer, spec: &AgentLaunch) -> Result<String> {
    let args: Vec<&str> = spec.args.iter().map(String::as_str).collect();
    let cwd = spec.cwd.as_ref().map(|p| p.to_string_lossy().into_owned());
    server.spawn_pane(
        spec.run_id.as_str(),
        spec.role.label(),
        harness_token(spec.harness),
        cwd.as_deref(),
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

/// Parse a harness back from its `@orc_harness` token (the inverse of [`harness_token`]) — used to
/// resolve a reconciled pane's adapter from its durable identity cache.
pub fn harness_from_token(token: &str) -> Option<Harness> {
    Harness::ALL
        .into_iter()
        .find(|h| harness_token(*h) == token)
}
