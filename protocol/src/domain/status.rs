//! `DomainStatus` — the **domain** facet of a worker (*what the work means*), owned by the engine.
//!
//! Distinct from [`RunState`](super::RunState) (liveness). [`DomainStatusKind`] is the unit
//! discriminant used by the legal-state matrix; [`DomainStatus`] is the value that also carries
//! payload (e.g. the review round, an authoritative counter per ADR-001).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The domain status of a worker. Internally tagged on `status` → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "status")]
pub enum DomainStatus {
    /// Producing the work product.
    Building,
    /// Under review on round `round` (the round counter is authoritative — never a projection).
    Reviewing { round: u32 },
    /// Has raised a question and cannot proceed until answered.
    Question,
    /// Blocked on an external dependency or human decision.
    Blocked,
    /// Actively resolving a condition (transient).
    Resolving,
    /// Not yet started (queued for dispatch).
    Pending,
    /// Deliberately paused.
    Paused,
    /// Completed.
    Done,
}

impl DomainStatus {
    /// The discriminant for matrix/legality checks.
    pub const fn kind(&self) -> DomainStatusKind {
        match self {
            DomainStatus::Building => DomainStatusKind::Building,
            DomainStatus::Reviewing { .. } => DomainStatusKind::Reviewing,
            DomainStatus::Question => DomainStatusKind::Question,
            DomainStatus::Blocked => DomainStatusKind::Blocked,
            DomainStatus::Resolving => DomainStatusKind::Resolving,
            DomainStatus::Pending => DomainStatusKind::Pending,
            DomainStatus::Paused => DomainStatusKind::Paused,
            DomainStatus::Done => DomainStatusKind::Done,
        }
    }
}

/// The unit discriminant of [`DomainStatus`]. Serializes as a TS string union.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum DomainStatusKind {
    Building,
    Reviewing,
    Question,
    Blocked,
    Resolving,
    Pending,
    Paused,
    Done,
}

impl DomainStatusKind {
    /// Every discriminant, for exhaustiveness tests and matrix enumeration.
    pub const ALL: [DomainStatusKind; 8] = [
        DomainStatusKind::Building,
        DomainStatusKind::Reviewing,
        DomainStatusKind::Question,
        DomainStatusKind::Blocked,
        DomainStatusKind::Resolving,
        DomainStatusKind::Pending,
        DomainStatusKind::Paused,
        DomainStatusKind::Done,
    ];

    /// A stable lower-case label. Exhaustive match (no catch-all).
    pub const fn label(self) -> &'static str {
        match self {
            DomainStatusKind::Building => "building",
            DomainStatusKind::Reviewing => "reviewing",
            DomainStatusKind::Question => "question",
            DomainStatusKind::Blocked => "blocked",
            DomainStatusKind::Resolving => "resolving",
            DomainStatusKind::Pending => "pending",
            DomainStatusKind::Paused => "paused",
            DomainStatusKind::Done => "done",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_matches_value_for_every_status() {
        let values = [
            DomainStatus::Building,
            DomainStatus::Reviewing { round: 2 },
            DomainStatus::Question,
            DomainStatus::Blocked,
            DomainStatus::Resolving,
            DomainStatus::Pending,
            DomainStatus::Paused,
            DomainStatus::Done,
        ];
        // One value per discriminant, and each maps back to a distinct kind.
        assert_eq!(values.len(), DomainStatusKind::ALL.len());
        let kinds: Vec<DomainStatusKind> = values.iter().map(DomainStatus::kind).collect();
        for k in DomainStatusKind::ALL {
            assert!(kinds.contains(&k), "missing a value for {k:?}");
        }
    }

    #[test]
    fn reviewing_round_round_trips() {
        let json = serde_json::to_string(&DomainStatus::Reviewing { round: 3 }).unwrap();
        assert_eq!(json, r#"{"status":"Reviewing","round":3}"#);
        let back: DomainStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(back, DomainStatus::Reviewing { round: 3 });
    }
}
