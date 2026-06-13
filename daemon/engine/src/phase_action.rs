//! **Phases-as-data** (ADR-005, decision (c)): each lifecycle phase carries — as data — the action it
//! takes and the condition it raises, so the orchestration fold advances a goal generically over the
//! configured rail with **no per-phase branching**. The canonical eight-phase rail is one *composition*
//! of these descriptors; a project may omit/reorder them and the engine drives it unchanged.
//!
//! The fold consults [`PhaseAction::for_phase`] on phase entry/completion; policy code never matches on
//! the [`LifecyclePhase`] variant directly. (Introducing a brand-new phase *kind* is a bounded domain
//! addition — adding a row here; composing/omitting/reordering the known phases is pure config data.)

use orc_protocol::domain::{AgentRole, ConditionKind, LifecyclePhase};

/// The lifecycle moment a per-goal "involve me" gate is consulted at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvolveMoment {
    /// Before Decompose — `when_to_involve_user_in_plan` (raises `PLAN_REVIEW`).
    Plan,
    /// On Review entry — `when_to_involve_user_in_goal_review` (a blocking `GoalReview` gate +
    /// `GOAL_REVIEW`; Deliver waits for the human go-ahead, composed with the reviewer verdict).
    GoalReview,
    /// Before executing delivery — `when_to_involve_user_in_delivery` (raises `DELIVERY`).
    Delivery,
}

/// The data-driven action descriptor for one lifecycle phase. Every field is data the fold reads —
/// not a branch it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseAction {
    pub phase: LifecyclePhase,
    /// An ephemeral role launched on entry to inhabit the goal (Investigate → Scout).
    pub launch_on_entry: Option<AgentRole>,
    /// Whether entering this phase triggers dispatch of `ready` beads (Dispatch).
    pub dispatches_on_entry: bool,
    /// Whether this phase routes the `worktree.setup_instructions` hook to the engineer as its first
    /// action (Setup).
    pub routes_worktree_setup: bool,
    /// The condition this phase raises for the user when it needs them / completes a deliverable
    /// (Plan → `PlanReview`, Review → `GoalReview`, Deliver → `Delivery`). `None` for phases that raise
    /// no condition by themselves.
    pub condition: Option<ConditionKind>,
    /// Whether this phase is gated by a per-goal involve-me decision (Plan, Deliver), and at which
    /// moment.
    pub involve: Option<InvolveMoment>,
}

impl PhaseAction {
    /// The descriptor for a phase. Exhaustive match (no catch-all) — adding a phase *kind* must add a
    /// row here, but composing/omitting/reordering the known phases needs no code change.
    pub const fn for_phase(phase: LifecyclePhase) -> PhaseAction {
        use ConditionKind as C;
        use LifecyclePhase as P;
        let (launch_on_entry, dispatches_on_entry, routes_worktree_setup, condition, involve) =
            match phase {
                // Investigate launches Scout sub-sessions (orchestrators don't read code themselves).
                P::Investigate => (Some(AgentRole::Scout), false, false, None, None),
                // Plan: gated by `when_to_involve_user_in_plan` → PLAN_REVIEW. (3b adds the board that
                // produces the plan feeding this gate; the gate + its condition are 3a's.)
                P::Plan => (
                    None,
                    false,
                    false,
                    Some(C::PlanReview),
                    Some(InvolveMoment::Plan),
                ),
                // Decompose: beads are created from the plan (agent-driven); no standing action here.
                P::Decompose => (None, false, false, None, None),
                // Dispatch: assign ready beads under the worker cap.
                P::Dispatch => (None, true, false, None, None),
                // Setup: route the worktree-setup hook to the engineer as its first action.
                P::Setup => (None, false, true, None, None),
                // Build: engineers work; driven by their WorkerSignals (no on-entry action).
                P::Build => (None, false, false, None, None),
                // Review: the goal-review gate (opt-in) before delivery — launch a goal reviewer and,
                // when the per-goal involve gate pauses, withhold a blocking `GoalReview` gate +
                // GOAL_REVIEW (resolved via the deployed `involve_gate`; Deliver waits for the human
                // approval composed with the reviewer verdict). (Only entered when goal review is
                // configured + all beads are done.)
                P::Review => (
                    Some(AgentRole::Reviewer),
                    false,
                    false,
                    Some(C::GoalReview),
                    Some(InvolveMoment::GoalReview),
                ),
                // Deliver: gated by `when_to_involve_user_in_delivery` → DELIVERY.
                P::Deliver => (
                    None,
                    false,
                    false,
                    Some(C::Delivery),
                    Some(InvolveMoment::Delivery),
                ),
            };
        PhaseAction {
            phase,
            launch_on_entry,
            dispatches_on_entry,
            routes_worktree_setup,
            condition,
            involve,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orc_protocol::domain::LIFECYCLE_PHASES;

    #[test]
    fn every_known_phase_has_a_descriptor() {
        // The table is total over the known phases — the fold never hits an undescribed phase.
        for p in LIFECYCLE_PHASES {
            let a = PhaseAction::for_phase(p);
            assert_eq!(a.phase, p);
        }
    }

    #[test]
    fn investigate_launches_a_scout_and_setup_routes_the_worktree_hook() {
        assert_eq!(
            PhaseAction::for_phase(LifecyclePhase::Investigate).launch_on_entry,
            Some(AgentRole::Scout)
        );
        assert!(PhaseAction::for_phase(LifecyclePhase::Setup).routes_worktree_setup);
        assert!(PhaseAction::for_phase(LifecyclePhase::Dispatch).dispatches_on_entry);
    }

    #[test]
    fn review_and_deliver_carry_their_conditions_as_data() {
        assert_eq!(
            PhaseAction::for_phase(LifecyclePhase::Review).condition,
            Some(ConditionKind::GoalReview)
        );
        assert_eq!(
            PhaseAction::for_phase(LifecyclePhase::Deliver).condition,
            Some(ConditionKind::Delivery)
        );
        assert_eq!(
            PhaseAction::for_phase(LifecyclePhase::Deliver).involve,
            Some(InvolveMoment::Delivery)
        );
    }
}
