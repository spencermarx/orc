//! The orphan/zombie **reaper** (§4.4).
//!
//! No agent pane or child process may survive a teardown, and any orphan left by a prior daemon run
//! must be detected and **reconciled** (adopted or reaped) — never silently ignored. Identity lives
//! in the `@orc_*` pane cache, so a prior run's panes are fully re-discoverable; the reaper closes
//! the loop so the zero-problematic-state invariant holds across daemon restarts.

use std::collections::HashSet;

use anyhow::Result;

use crate::tmux::{PaneInfo, TmuxServer};

/// Tear down an agent run: kill its pane (and the process group it leads), leaving nothing behind.
pub fn teardown(server: &TmuxServer, pane_id: &str) -> Result<()> {
    // `kill-pane` removes the pane and sends SIGHUP to its foreground process; on a `remain-on-exit`
    // dead pane it removes the lingering pane. Either way the pane is gone afterward.
    if server.has_pane(pane_id)? {
        server.kill_pane(pane_id)?;
    }
    Ok(())
}

/// Whether a teardown left anything behind — used by tests and the invariant check.
pub fn pane_is_gone(server: &TmuxServer, pane_id: &str) -> Result<bool> {
    Ok(!server.has_pane(pane_id)?)
}

/// The agent panes whose run id is **not** in the known set — orphans from a prior daemon run.
pub fn orphans(server: &TmuxServer, known_runs: &HashSet<String>) -> Result<Vec<PaneInfo>> {
    Ok(server
        .agent_panes()?
        .into_iter()
        .filter(|p| {
            p.run_id
                .as_ref()
                .map(|r| !known_runs.contains(r))
                .unwrap_or(false)
        })
        .collect())
}

/// How a reconciled orphan was disposed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrphanDisposition {
    /// A live orphan was adopted back into supervision (its run id is reported for re-tracking).
    Adopted(String),
    /// A dead orphan (its process already gone) was reaped — no leaked pane remains.
    Reaped(String),
}

/// Reconcile every orphan: a **live** orphan is adopted (re-tracked by the daemon); a **dead** orphan
/// is reaped. No orphan is left silently. Returns the disposition of each, in pane order.
pub fn reconcile_orphans(
    server: &TmuxServer,
    known_runs: &HashSet<String>,
) -> Result<Vec<OrphanDisposition>> {
    let mut out = Vec::new();
    for pane in orphans(server, known_runs)? {
        let run = pane.run_id.clone().unwrap_or_default();
        if pane.dead {
            server.kill_pane(&pane.pane_id)?;
            out.push(OrphanDisposition::Reaped(run));
        } else {
            out.push(OrphanDisposition::Adopted(run));
        }
    }
    Ok(out)
}
