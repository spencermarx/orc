//! `RunState` — the **liveness** facet of a worker, owned by the supervisor's observations.
//!
//! This is *what the process is doing*, distinct from the domain [`DomainStatus`](super::DomainStatus)
//! (*what the work means*). The split is the v1 antidote (ADR-006): supervision reports liveness
//! facts; the engine's health policy decides domain health.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The liveness state of a supervised worker. Serializes as a bare string (a TS string union).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum RunState {
    /// Alive but doing nothing right now (e.g. queued, or finished a turn).
    Idle,
    /// Actively producing output.
    Working,
    /// Alive and waiting for input it cannot proceed without (a question/permission/blocker).
    Awaiting,
    /// Expected to be working but has stopped emitting past the stall threshold.
    Stalled,
    /// The process is gone (crashed or exited); unrecoverable without a respawn.
    Dead,
}

impl RunState {
    /// Every variant, for exhaustiveness tests and matrix enumeration.
    pub const ALL: [RunState; 5] = [
        RunState::Idle,
        RunState::Working,
        RunState::Awaiting,
        RunState::Stalled,
        RunState::Dead,
    ];

    /// A stable lower-case label. Exhaustive match (no catch-all) — adding a variant fails to compile.
    pub const fn label(self) -> &'static str {
        match self {
            RunState::Idle => "idle",
            RunState::Working => "working",
            RunState::Awaiting => "awaiting",
            RunState::Stalled => "stalled",
            RunState::Dead => "dead",
        }
    }

    /// Whether this is a *problematic* liveness state the health policy must resolve.
    pub const fn is_problematic(self) -> bool {
        match self {
            RunState::Stalled | RunState::Dead => true,
            RunState::Idle | RunState::Working | RunState::Awaiting => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_variants_have_distinct_labels() {
        let mut labels: Vec<&str> = RunState::ALL.iter().map(|r| r.label()).collect();
        let count = labels.len();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(
            labels.len(),
            count,
            "labels must be distinct and ALL exhaustive"
        );
    }

    #[test]
    fn serde_round_trips_every_variant() {
        for r in RunState::ALL {
            let json = serde_json::to_string(&r).unwrap();
            let back: RunState = serde_json::from_str(&json).unwrap();
            assert_eq!(r, back);
        }
        assert_eq!(
            serde_json::to_string(&RunState::Working).unwrap(),
            "\"Working\""
        );
    }
}
