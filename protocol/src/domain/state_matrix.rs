//! The legal `RunState × DomainStatus` matrix — *exactly where the v1 stale/blocked/unanswered
//! leaks lived* (high-level plan §6).
//!
//! [`allowed_run_states`] enumerates, per domain-status discriminant, the liveness states that are
//! legal. [`NodeState`] is a value object whose only constructors validate against the matrix, so an
//! illegal combination is **unrepresentable** by construction and **rejected at the boundary** on
//! deserialization (the wire cannot smuggle in an `Idle + Building`, i.e. a silently stalled agent).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::run_state::RunState;
use super::status::{DomainStatus, DomainStatusKind};

/// The liveness states that are legal for a given domain-status discriminant.
///
/// Exhaustive over [`DomainStatusKind`] (no catch-all): adding a status fails to compile until its
/// legal liveness set is declared here — the matrix can never silently omit a state.
pub const fn allowed_run_states(kind: DomainStatusKind) -> &'static [RunState] {
    use DomainStatusKind as K;
    use RunState::*;
    match kind {
        // Queued, not yet dispatched — alive but idle, never "working" yet.
        K::Pending => &[Idle],
        // Active production: working, or it stopped emitting (stalled), or the process died.
        K::Building => &[Working, Stalled, Dead],
        // A reviewer working a verdict: same active shape.
        K::Reviewing => &[Working, Stalled, Dead],
        // Awaiting an answer — or died with the question unanswered (a leak we must represent
        // so the engine can escalate it).
        K::Question => &[Awaiting, Dead],
        // Awaiting an unblock — or died blocked.
        K::Blocked => &[Awaiting, Dead],
        // Actively resolving a condition.
        K::Resolving => &[Working, Stalled, Dead],
        // Deliberately paused — alive and idle.
        K::Paused => &[Idle],
        // Completed — idle, or the run was reaped.
        K::Done => &[Idle, Dead],
    }
}

/// Whether a (run-state, status) pairing is legal.
pub fn is_legal(run: RunState, status: DomainStatusKind) -> bool {
    allowed_run_states(status).contains(&run)
}

/// All legal (run-state, status-kind) combinations, derived from the matrix.
pub fn legal_combinations() -> Vec<(RunState, DomainStatusKind)> {
    let mut out = Vec::new();
    for kind in DomainStatusKind::ALL {
        for &run in allowed_run_states(kind) {
            out.push((run, kind));
        }
    }
    out
}

/// Raised when a [`NodeState`] is constructed (or deserialized) with an illegal combination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IllegalStateError {
    pub run: RunState,
    pub status: DomainStatusKind,
}

impl std::fmt::Display for IllegalStateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "illegal node state: run-state `{}` is not legal for domain status `{}`",
            self.run.label(),
            self.status.label()
        )
    }
}

impl std::error::Error for IllegalStateError {}

/// A validated pairing of a worker's liveness ([`RunState`]) and domain meaning ([`DomainStatus`]).
///
/// The fields are private and the only constructor validates against the matrix, so an illegal
/// `NodeState` cannot exist. `Serialize` emits `{ run, status }`; the hand-written `Deserialize`
/// re-validates, so the boundary rejects illegal states (a generic catch-all default can never
/// reconstruct one).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct NodeState {
    run: RunState,
    status: DomainStatus,
}

impl NodeState {
    /// Construct a validated state, or reject the illegal combination.
    pub fn new(run: RunState, status: DomainStatus) -> Result<Self, IllegalStateError> {
        if is_legal(run, status.kind()) {
            Ok(Self { run, status })
        } else {
            Err(IllegalStateError {
                run,
                status: status.kind(),
            })
        }
    }

    pub fn run(&self) -> RunState {
        self.run
    }

    pub fn status(&self) -> &DomainStatus {
        &self.status
    }
}

impl<'de> Deserialize<'de> for NodeState {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Repr {
            run: RunState,
            status: DomainStatus,
        }
        let repr = Repr::deserialize(deserializer)?;
        NodeState::new(repr.run, repr.status).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validating_constructor_rejects_the_stale_leak() {
        // The canonical v1 leak: "should be building" but the process is idle.
        assert!(NodeState::new(RunState::Idle, DomainStatus::Building).is_err());
        // The legal counterpart.
        assert!(NodeState::new(RunState::Working, DomainStatus::Building).is_ok());
    }

    #[test]
    fn representative_legal_and_illegal_pairs() {
        // Legal.
        assert!(NodeState::new(RunState::Idle, DomainStatus::Pending).is_ok());
        assert!(NodeState::new(RunState::Awaiting, DomainStatus::Question).is_ok());
        assert!(NodeState::new(RunState::Awaiting, DomainStatus::Blocked).is_ok());
        assert!(NodeState::new(RunState::Working, DomainStatus::Reviewing { round: 1 }).is_ok());
        assert!(NodeState::new(RunState::Dead, DomainStatus::Done).is_ok());
        // Illegal.
        assert!(NodeState::new(RunState::Working, DomainStatus::Question).is_err());
        assert!(NodeState::new(RunState::Idle, DomainStatus::Reviewing { round: 1 }).is_err());
        assert!(NodeState::new(RunState::Stalled, DomainStatus::Pending).is_err());
        assert!(NodeState::new(RunState::Awaiting, DomainStatus::Building).is_err());
    }

    #[test]
    fn matrix_is_complete_and_minimal() {
        // Every status discriminant has at least one legal liveness state (no orphan status).
        for kind in DomainStatusKind::ALL {
            assert!(
                !allowed_run_states(kind).is_empty(),
                "{kind:?} has no legal run-state"
            );
        }
        // The enumerated count is exactly the hand-verified matrix size.
        assert_eq!(legal_combinations().len(), 17);
    }

    #[test]
    fn deserialization_rejects_illegal_state_at_the_boundary() {
        // A legal state decodes…
        let ok = r#"{"run":"Working","status":{"status":"Building"}}"#;
        let decoded: NodeState = serde_json::from_str(ok).unwrap();
        assert_eq!(decoded.run(), RunState::Working);

        // …an illegal one is rejected, not silently defaulted.
        let bad = r#"{"run":"Idle","status":{"status":"Building"}}"#;
        let err = serde_json::from_str::<NodeState>(bad).unwrap_err();
        assert!(err.to_string().contains("illegal node state"), "got: {err}");
    }

    #[test]
    fn serialize_then_deserialize_round_trips_every_legal_state() {
        for (run, kind) in legal_combinations() {
            let status = match kind {
                DomainStatusKind::Building => DomainStatus::Building,
                DomainStatusKind::Reviewing => DomainStatus::Reviewing { round: 1 },
                DomainStatusKind::Question => DomainStatus::Question,
                DomainStatusKind::Blocked => DomainStatus::Blocked,
                DomainStatusKind::Resolving => DomainStatus::Resolving,
                DomainStatusKind::Pending => DomainStatus::Pending,
                DomainStatusKind::Paused => DomainStatus::Paused,
                DomainStatusKind::Done => DomainStatus::Done,
            };
            let state = NodeState::new(run, status).unwrap();
            let json = serde_json::to_string(&state).unwrap();
            let back: NodeState = serde_json::from_str(&json).unwrap();
            assert_eq!(state, back);
        }
    }
}
