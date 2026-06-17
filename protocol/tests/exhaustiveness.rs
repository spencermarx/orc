//! §3.6 — exhaustiveness (no catch-all; never-default) and the legal-state matrix, exercised
//! through the public domain API.

use orc_protocol::domain::{
    is_legal, legal_combinations, AgentCommandTag, AgentRole, AwaitingKind, CommandFamily,
    ConditionKind, DomainSignalTag, DomainStatus, DomainStatusKind, EntityCommandTag, EventTag,
    FoundKind, GateKind, Harness, LifecyclePhase, ObservationSource, ReviewVerdictTag, Routing,
    RunState, SupervisionTier, WorkerSignalTag, CONDITION_KINDS, GATE_KINDS, LIFECYCLE_PHASES,
};
use orc_protocol::wire::{QueryResultTag, QueryTag};

#[test]
fn all_arrays_are_complete() {
    // The `ALL`/`*_KINDS` constants are the exhaustiveness witnesses used across the codebase.
    assert_eq!(RunState::ALL.len(), 5);
    assert_eq!(DomainStatusKind::ALL.len(), 8);
    assert_eq!(AgentRole::ALL.len(), 8);
    assert_eq!(Harness::ALL.len(), 5);
    assert_eq!(CONDITION_KINDS.len(), 10);
    assert_eq!(GATE_KINDS.len(), 5);
    assert_eq!(GateKind::ALL.len(), 5);
    assert_eq!(LIFECYCLE_PHASES.len(), 8);
    assert_eq!(SupervisionTier::ALL.len(), 2);
    assert_eq!(CommandFamily::ALL.len(), 2);
    assert_eq!(EntityCommandTag::ALL.len(), 11);
    assert_eq!(AgentCommandTag::ALL.len(), 7);
    assert_eq!(EventTag::ALL.len(), 22);
    assert_eq!(QueryTag::ALL.len(), 13);
    assert_eq!(QueryResultTag::ALL.len(), 13);
    assert_eq!(Routing::ALL.len(), 3);
    assert_eq!(AwaitingKind::ALL.len(), 4);
    assert_eq!(ObservationSource::ALL.len(), 2);
    assert_eq!(WorkerSignalTag::ALL.len(), 6);
    assert_eq!(FoundKind::ALL.len(), 2);
    assert_eq!(DomainSignalTag::ALL.len(), 2);
    assert_eq!(ReviewVerdictTag::ALL.len(), 2);
}

#[test]
fn the_legal_state_matrix_is_consistent() {
    // Cross-check the validating constructor against the matrix over the full product space.
    let mut legal = 0usize;
    for run in RunState::ALL {
        for kind in DomainStatusKind::ALL {
            let status = sample_status(kind);
            let constructed = orc_protocol::domain::NodeState::new(run, status).is_ok();
            assert_eq!(
                constructed,
                is_legal(run, kind),
                "matrix vs constructor disagree"
            );
            if constructed {
                legal += 1;
            }
        }
    }
    assert_eq!(legal, legal_combinations().len());
}

#[test]
fn tagged_unions_never_default_on_unknown_tags() {
    // Unknown discriminants must be rejected, never silently folded into a default arm.
    assert!(serde_json::from_str::<RunState>("\"Bogus\"").is_err());
    assert!(serde_json::from_str::<DomainStatus>(r#"{"status":"Bogus"}"#).is_err());
    assert!(serde_json::from_str::<ConditionKind>("\"Nope\"").is_err());
    assert!(serde_json::from_str::<LifecyclePhase>("\"Yesterday\"").is_err());
    assert!(serde_json::from_str::<AgentRole>("\"Wizard\"").is_err());
    assert!(
        serde_json::from_str::<orc_protocol::domain::WorkerSignal>(r#"{"signal":"Nope"}"#).is_err()
    );
}

fn sample_status(kind: DomainStatusKind) -> DomainStatus {
    match kind {
        DomainStatusKind::Building => DomainStatus::Building,
        DomainStatusKind::Reviewing => DomainStatus::Reviewing { round: 1 },
        DomainStatusKind::Question => DomainStatus::Question,
        DomainStatusKind::Blocked => DomainStatus::Blocked,
        DomainStatusKind::Resolving => DomainStatus::Resolving,
        DomainStatusKind::Pending => DomainStatus::Pending,
        DomainStatusKind::Paused => DomainStatus::Paused,
        DomainStatusKind::Done => DomainStatus::Done,
    }
}
