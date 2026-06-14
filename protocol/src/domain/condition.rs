//! The nine conditions, as **data-driven descriptors** (ADR-003).
//!
//! Each condition carries its metadata — needs-you flag, auto-resolve trigger, KIND label, routing —
//! in a single [`ConditionDescriptor`] consumed generically. Adding or adjusting a condition is a
//! data change here, not edits scattered across emitter, projection, and UI code. `RESOLVED` is a
//! log entry, never a condition (so it is not one of the nine).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::EntityRef;
use super::ids::ConditionId;

/// The nine condition kinds. Serializes as a TS string union.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum ConditionKind {
    /// A co-planning plan is ready for your review.
    PlanReview,
    /// An agent asked a question it cannot proceed without.
    Question,
    /// An agent is blocked on a dependency or decision.
    Blocked,
    /// A goal's work is ready for your review.
    GoalReview,
    /// A goal is ready to deliver and needs your go-ahead.
    Delivery,
    /// The hard safety net escalated something to you.
    Escalation,
    /// A plan was invalidated by new information (FYI).
    PlanInvalidated,
    /// Dispatch hit the configured capacity (FYI).
    Capacity,
    /// A goal completed (FYI/ack).
    GoalComplete,
}

/// Every condition kind, in declaration order.
pub const CONDITION_KINDS: [ConditionKind; 9] = [
    ConditionKind::PlanReview,
    ConditionKind::Question,
    ConditionKind::Blocked,
    ConditionKind::GoalReview,
    ConditionKind::Delivery,
    ConditionKind::Escalation,
    ConditionKind::PlanInvalidated,
    ConditionKind::Capacity,
    ConditionKind::GoalComplete,
];

/// Whether a condition demands your attention or is informational.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum NeedsYou {
    /// Counts toward the "Needs you" rollup (read ≠ resolved).
    NeedsYou,
    /// Informational / acknowledge-only.
    Fyi,
}

/// The typed event that auto-resolves a condition (binds emit↔resolve).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum AutoResolveTrigger {
    PlanApproved,
    AnswerProvided,
    BlockerCleared,
    GoalReviewApproved,
    DeliveryConfirmed,
    EscalationHandled,
    Replanned,
    CapacityFreed,
    Acknowledged,
}

/// Where a condition surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Routing {
    /// A triage row in the Inbox (and a node badge).
    Inbox,
    /// A node badge only (ambient, acknowledge-only).
    Ambient,
}

/// The **typed reason** a condition was raised (3c) — the wire/store-safe projection of the engine's
/// internal `SafetyTrigger`. The deployed model captured this only as a free `detail` string; the typed
/// cause lets policy reason over *why* an escalation exists (the load-bearing case: a budget cap — the
/// `ready()` circuit-breaker pauses new dispatch while an `Escalation` with `cause = Budget` is open on
/// the scope). The engine `SafetyTrigger` type does **not** leak into `protocol`; this is its projection.
/// `Escalation` is the only kind that carries a cause today; other kinds carry `None` (the kind is the
/// reason). A unit enum — its own exhaustiveness witness via [`CONDITION_CAUSES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum ConditionCause {
    /// Review rounds exhausted (bounded loop hit its cap).
    MaxRounds,
    /// A merge conflict the resolver could not settle.
    ConflictUnsettled,
    /// An out-of-scope discovery that needs a human call.
    OutOfScope,
    /// A worker exhausted its respawns (Dead) — never auto-torn-down.
    Dead,
    /// A budget cap was exceeded (3c) — the cause the `ready()` circuit-breaker keys on.
    Budget,
}

/// Every condition cause, in declaration order (the exhaustiveness witness).
pub const CONDITION_CAUSES: [ConditionCause; 5] = [
    ConditionCause::MaxRounds,
    ConditionCause::ConflictUnsettled,
    ConditionCause::OutOfScope,
    ConditionCause::Dead,
    ConditionCause::Budget,
];

impl ConditionCause {
    pub const ALL: [ConditionCause; 5] = CONDITION_CAUSES;
}

/// The data-driven metadata for one condition kind.
///
/// A Rust-internal derived helper (computed from [`ConditionKind`] via the single data table); the
/// wire carries [`ConditionKind`] and the UI derives its own metadata, so this is not a wire type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConditionDescriptor {
    pub kind: ConditionKind,
    pub needs_you: NeedsYou,
    pub auto_resolve_on: AutoResolveTrigger,
    pub kind_label: &'static str,
    pub routing: Routing,
}

impl ConditionKind {
    /// The descriptor for this kind. Exhaustive match (no catch-all) — the single data table.
    pub const fn descriptor(self) -> ConditionDescriptor {
        use AutoResolveTrigger as T;
        use ConditionKind as C;
        use NeedsYou::{Fyi, NeedsYou as Yes};
        use Routing::{Ambient, Inbox};
        let (needs_you, auto_resolve_on, kind_label, routing) = match self {
            C::PlanReview => (Yes, T::PlanApproved, "PLAN_REVIEW", Inbox),
            C::Question => (Yes, T::AnswerProvided, "QUESTION", Inbox),
            C::Blocked => (Yes, T::BlockerCleared, "BLOCKED", Inbox),
            C::GoalReview => (Yes, T::GoalReviewApproved, "GOAL_REVIEW", Inbox),
            C::Delivery => (Yes, T::DeliveryConfirmed, "DELIVERY", Inbox),
            C::Escalation => (Yes, T::EscalationHandled, "ESCALATION", Inbox),
            C::PlanInvalidated => (Fyi, T::Replanned, "PLAN_INVALIDATED", Ambient),
            C::Capacity => (Fyi, T::CapacityFreed, "CAPACITY", Ambient),
            C::GoalComplete => (Fyi, T::Acknowledged, "GOAL_COMPLETE", Ambient),
        };
        ConditionDescriptor {
            kind: self,
            needs_you,
            auto_resolve_on,
            kind_label,
            routing,
        }
    }

    /// Derived generically from the descriptor — no per-condition branching.
    pub const fn needs_you(self) -> bool {
        matches!(self.descriptor().needs_you, NeedsYou::NeedsYou)
    }
}

/// A live condition occurrence on an entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Condition {
    pub id: ConditionId,
    pub kind: ConditionKind,
    pub on: EntityRef,
    pub detail: Option<String>,
    /// The **typed reason** this condition was raised (3c) — `Some` for an `Escalation` carrying a
    /// cause (e.g. `Budget`), `None` where the kind itself is the reason. The wire/store projection of
    /// the engine's `SafetyTrigger`.
    pub cause: Option<ConditionCause>,
}

impl Condition {
    pub fn descriptor(&self) -> ConditionDescriptor {
        self.kind.descriptor()
    }

    /// The "Needs you" rollup derives from the descriptor.
    pub fn counts_toward_needs_you(&self) -> bool {
        self.kind.needs_you()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_exactly_nine_conditions() {
        assert_eq!(CONDITION_KINDS.len(), 9);
    }

    #[test]
    fn there_are_exactly_five_condition_causes_that_never_default() {
        // CONDITION_KINDS stays 9; the cause is a separate typed projection (3c).
        assert_eq!(CONDITION_CAUSES.len(), 5);
        assert_eq!(ConditionCause::ALL.len(), 5);
        for c in CONDITION_CAUSES {
            let json = serde_json::to_string(&c).unwrap();
            assert_eq!(serde_json::from_str::<ConditionCause>(&json).unwrap(), c);
        }
        assert!(serde_json::from_str::<ConditionCause>("\"Vibes\"").is_err());
    }

    #[test]
    fn exactly_six_conditions_need_you() {
        let n = CONDITION_KINDS.iter().filter(|c| c.needs_you()).count();
        assert_eq!(n, 6);
    }

    #[test]
    fn every_kind_has_a_descriptor_with_a_distinct_label() {
        let mut labels: Vec<&str> = CONDITION_KINDS
            .iter()
            .map(|c| c.descriptor().kind_label)
            .collect();
        let count = labels.len();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), count, "KIND labels must be distinct");
    }

    #[test]
    fn needs_you_conditions_route_to_inbox_fyi_are_ambient() {
        // Routing derives from the descriptor, not bespoke branching.
        for c in CONDITION_KINDS {
            let d = c.descriptor();
            match d.needs_you {
                NeedsYou::NeedsYou => assert_eq!(d.routing, Routing::Inbox, "{c:?}"),
                NeedsYou::Fyi => assert_eq!(d.routing, Routing::Ambient, "{c:?}"),
            }
        }
    }

    #[test]
    fn rollup_derives_from_descriptors() {
        use super::super::ids::ConditionId;
        let conditions = [
            Condition {
                id: ConditionId::new("c1"),
                kind: ConditionKind::Question,
                on: EntityRef::Bead(super::super::ids::BeadId::new("b1")),
                detail: Some("which db?".into()),
                cause: None,
            },
            Condition {
                id: ConditionId::new("c2"),
                kind: ConditionKind::Capacity,
                on: EntityRef::Project(super::super::ids::ProjectId::new("p1")),
                detail: None,
                cause: None,
            },
        ];
        let needs = conditions
            .iter()
            .filter(|c| c.counts_toward_needs_you())
            .count();
        assert_eq!(needs, 1);
    }
}
