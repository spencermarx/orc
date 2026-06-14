//! Withheld **gates, as data-driven descriptors** (M2) — the durable analog of conditions-as-data.
//!
//! A gate is a pause point the orchestrator withholds an action at until an explicit human `Approve`
//! releases it (dispatch / merge / goal-review / delivery). Unlike the deployed per-gate booleans
//! (`awaiting_merge_approval`, `delivery_pending`), a withheld gate is **durable data** — persisted
//! through the transactional seam as a `WithholdGate`/`ReleaseGate` entity-command pair with paired
//! activity events, so it **survives a daemon restart** (the record `add-restart-and-resume-continuity`
//! rebuilds from). At most **one** withheld gate per entity is an enforced invariant.
//!
//! Each kind carries — as data — the optional user-facing [`ConditionKind`] it surfaces while
//! withheld, so the generic release resolves the paired condition via that condition's descriptor's
//! auto-resolve trigger (no per-gate branching).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::condition::ConditionKind;

/// The five withheld-gate kinds. Serializes as a TS string union.
///
/// `Dispatch`/`Merge` surface no user-facing condition (they are reflected in the bead's read-model
/// state); `GoalReview`/`Delivery`/`Plan` each pair with their user-facing [`ConditionKind`] in the
/// Inbox. (3b's co-planning board withholds `Plan` once the Captain presents the synthesized plan;
/// **3c consults the open-condition query for budget — it adds no `GateKind`**, because a budget cap
/// clears autonomously on spend-drop/new-month, never by a human `Approve`, and is per-scope, which
/// would collide with the at-most-one-gate-per-entity invariant.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum GateKind {
    /// A ready bead's dispatch is withheld (`gates.dispatch = Ask`) until approved.
    Dispatch,
    /// An approved bead's ff-merge is withheld (`gates.merge = Ask`) until approved.
    Merge,
    /// A goal's delivery is withheld pending the human's goal-review go-ahead.
    GoalReview,
    /// A goal's delivery pipeline is withheld pending the human's delivery go-ahead.
    Delivery,
    /// A goal's co-planning plan is withheld pending the human's plan review (3b) — surfaces
    /// `PLAN_REVIEW`; the generic `Approve{plan_version}` release resolves it and decomposes.
    Plan,
}

/// Every gate kind, in declaration order (the exhaustiveness witness).
pub const GATE_KINDS: [GateKind; 5] = [
    GateKind::Dispatch,
    GateKind::Merge,
    GateKind::GoalReview,
    GateKind::Delivery,
    GateKind::Plan,
];

impl GateKind {
    pub const ALL: [GateKind; 5] = GATE_KINDS;

    /// The user-facing [`ConditionKind`] this gate surfaces while withheld, or `None` for a gate
    /// reflected only in read-model state. The **generic release** resolves this paired condition via
    /// its descriptor's auto-resolve trigger — so a released gate never leaks an open condition.
    /// Exhaustive match (no catch-all) — a new kind must declare its pairing here.
    pub const fn paired_condition(self) -> Option<ConditionKind> {
        match self {
            GateKind::Dispatch => None,
            GateKind::Merge => None,
            GateKind::GoalReview => Some(ConditionKind::GoalReview),
            GateKind::Delivery => Some(ConditionKind::Delivery),
            GateKind::Plan => Some(ConditionKind::PlanReview),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::AutoResolveTrigger;

    #[test]
    fn there_are_exactly_five_gate_kinds() {
        assert_eq!(GATE_KINDS.len(), 5);
        assert_eq!(GateKind::ALL.len(), 5);
    }

    #[test]
    fn paired_conditions_resolve_through_their_descriptor() {
        // The surfacing gates pair with their user-facing condition; the release resolves it via
        // that condition's auto-resolve trigger (no open-condition leak).
        assert_eq!(
            GateKind::GoalReview.paired_condition(),
            Some(ConditionKind::GoalReview)
        );
        assert_eq!(
            GateKind::Delivery.paired_condition(),
            Some(ConditionKind::Delivery)
        );
        // 3b's Plan gate surfaces PLAN_REVIEW; the generic Approve release resolves it via PlanApproved.
        assert_eq!(
            GateKind::Plan.paired_condition(),
            Some(ConditionKind::PlanReview)
        );
        assert_eq!(
            GateKind::Plan
                .paired_condition()
                .unwrap()
                .descriptor()
                .auto_resolve_on,
            AutoResolveTrigger::PlanApproved
        );
        assert_eq!(GateKind::Dispatch.paired_condition(), None);
        assert_eq!(GateKind::Merge.paired_condition(), None);
        // The Delivery gate's paired condition auto-resolves on DeliveryConfirmed (the leak fix).
        assert_eq!(
            GateKind::Delivery
                .paired_condition()
                .unwrap()
                .descriptor()
                .auto_resolve_on,
            AutoResolveTrigger::DeliveryConfirmed
        );
    }

    #[test]
    fn gate_kind_round_trips_and_never_defaults() {
        for g in GATE_KINDS {
            let json = serde_json::to_string(&g).unwrap();
            assert_eq!(serde_json::from_str::<GateKind>(&json).unwrap(), g);
        }
        assert!(serde_json::from_str::<GateKind>("\"Telekinesis\"").is_err());
    }
}
