//! Detecting problematic session states (§5.6) from **real** tmux observation.
//!
//! The five failure modes — hung, zombie, stalled, orphaned, unanswered — are each induced by a
//! `fake-agent` script and detected here through observable signals (pane liveness, frame
//! stability, captured content, and reconcile against the known-run set). No session is ever left in
//! an unknown state. Full health *policy* (the stall/restart/dead timeouts) is Phase 1; this proves
//! the signals are observable.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use orc_supervisor::{PaneInfo, TmuxServer};

/// The classified states a pane can be in (Phase 0 vocabulary).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblematicState {
    Healthy,
    Stalled,
    Hung,
    Zombie,
    Orphaned,
    Unanswered,
}

fn pane(server: &TmuxServer, pane_id: &str) -> Result<Option<PaneInfo>> {
    Ok(server
        .list_panes()?
        .into_iter()
        .find(|p| p.pane_id == pane_id))
}

/// Present and not dead.
pub fn is_alive(server: &TmuxServer, pane_id: &str) -> Result<bool> {
    Ok(pane(server, pane_id)?.map(|p| !p.dead).unwrap_or(false))
}

/// A **zombie**: the process exited but the pane lingers (`pane_dead = 1`) — discoverable, not
/// vanished, so a death is never mistaken for a live agent.
pub fn is_zombie(server: &TmuxServer, pane_id: &str) -> Result<bool> {
    Ok(pane(server, pane_id)?.map(|p| p.dead).unwrap_or(false))
}

/// An **orphan**: a live agent pane whose run id the supervisor does not know about (e.g. left by a
/// prior daemon run). Found by reconciling tmux against the known-run set.
pub fn is_orphaned(
    server: &TmuxServer,
    pane_id: &str,
    known_runs: &HashSet<String>,
) -> Result<bool> {
    match pane(server, pane_id)? {
        Some(p) => Ok(p.run_id.map(|r| !known_runs.contains(&r)).unwrap_or(false)),
        None => Ok(false),
    }
}

pub fn capture(server: &TmuxServer, pane_id: &str) -> Result<String> {
    server.capture_pane(pane_id)
}

pub fn capture_contains(server: &TmuxServer, pane_id: &str, needle: &str) -> Result<bool> {
    Ok(server.capture_pane(pane_id)?.contains(needle))
}

/// Whether the pane's frame is **stable** (unchanged) across a window — the quiescence signal behind
/// stalled/hung. A working agent (e.g. a ticking spinner) changes its frame and is *not* stable.
pub fn frame_stable(server: &TmuxServer, pane_id: &str, window: Duration) -> Result<bool> {
    let first = server.capture_pane(pane_id)?;
    std::thread::sleep(window); // a frame-stability observation window, not a synchronization sleep
    let second = server.capture_pane(pane_id)?;
    Ok(first == second)
}

/// Locate the `fake-agent` binary next to the test binary, building it if necessary so the harness
/// is self-sufficient under `cargo test -p orc-harness`.
pub fn fake_agent_bin() -> PathBuf {
    let exe = std::env::current_exe().expect("current_exe");
    // .../target/<profile>/deps/<test-bin>  →  .../target/<profile>/fake-agent
    let profile_dir = exe
        .parent()
        .and_then(|p| p.parent())
        .expect("target/<profile>");
    let bin = profile_dir.join("fake-agent");
    if !bin.exists() {
        let _ = std::process::Command::new(env!("CARGO"))
            .args(["build", "-p", "fake-agent"])
            .status();
    }
    bin
}
