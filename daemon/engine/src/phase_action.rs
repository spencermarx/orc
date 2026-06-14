//! **Phases-as-data** (ADR-005, decision (c)): each lifecycle phase carries — as data — the action it
//! takes and the condition it raises, so the orchestration fold advances a goal generically over the
//! configured rail with **no per-phase branching**. The canonical eight-phase rail is one *composition*
//! of these descriptors; a project may omit/reorder them and the engine drives it unchanged.
//!
//! The fold consults [`PhaseAction::for_phase`] on phase entry/completion; policy code never matches on
//! the [`LifecyclePhase`] variant directly. (Introducing a brand-new phase *kind* is a bounded domain
//! addition — adding a row here; composing/omitting/reordering the known phases is pure config data.)

use orc_protocol::domain::{AgentRole, ConditionKind, LifecyclePhase};

/// What a phase launches on entry — **data, not a branch** (ADR-005). The deployed
/// `Option<AgentRole>` is migrated to this three-way so the Plan phase can carry a whole **roster**
/// (the co-planning board, 3b) without an `if phase == Plan` special case: the fold reads the spec
/// and emits the matching launch effect. `Roster` names the intent; the edge expands it from
/// `ResolvedConfig.roster` (with the 3b default-five fallback) — roster-as-config never enters the fold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchSpec {
    /// Nothing launches on entry (Plan-less phases, Decompose, Dispatch, Setup, Build).
    None,
    /// A single ephemeral role inhabits the goal on entry (Investigate → Scout, Review → Reviewer).
    Role(AgentRole),
    /// The co-planning board roster launches (Plan) — expanded at the edge.
    Roster,
}

/// The unit discriminant of [`LaunchSpec`], for exhaustiveness checks (the deployed `*Tag` idiom for
/// data-carrying engine unions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LaunchSpecTag {
    None,
    Role,
    Roster,
}

impl LaunchSpec {
    /// Exhaustive match (no catch-all) — adding a variant fails to compile until it is tagged.
    pub const fn tag(self) -> LaunchSpecTag {
        match self {
            LaunchSpec::None => LaunchSpecTag::None,
            LaunchSpec::Role(_) => LaunchSpecTag::Role,
            LaunchSpec::Roster => LaunchSpecTag::Roster,
        }
    }
}

impl LaunchSpecTag {
    pub const ALL: [LaunchSpecTag; 3] = [
        LaunchSpecTag::None,
        LaunchSpecTag::Role,
        LaunchSpecTag::Roster,
    ];
}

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
    /// What launches on entry to inhabit the goal — a single role, the board roster, or nothing
    /// (Investigate → `Role(Scout)`, Review → `Role(Reviewer)`, Plan → `Roster`).
    pub launch_on_entry: LaunchSpec,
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
                P::Investigate => (LaunchSpec::Role(AgentRole::Scout), false, false, None, None),
                // Plan: launches the co-planning **board roster** (3b). The involve gate
                // (`when_to_involve_user_in_plan` → PLAN_REVIEW) is consulted at the *present*, after
                // the Captain synthesizes — not on bare Plan entry (3b moved it there as a durable
                // `GateKind::Plan` withhold); the descriptor carries the moment as data.
                P::Plan => (
                    LaunchSpec::Roster,
                    false,
                    false,
                    Some(C::PlanReview),
                    Some(InvolveMoment::Plan),
                ),
                // Decompose: beads are created from the approved plan (3b's `decompose`); no standing
                // on-entry action here.
                P::Decompose => (LaunchSpec::None, false, false, None, None),
                // Dispatch: assign ready beads under the worker cap.
                P::Dispatch => (LaunchSpec::None, true, false, None, None),
                // Setup: route the worktree-setup hook to the engineer as its first action.
                P::Setup => (LaunchSpec::None, false, true, None, None),
                // Build: engineers work; driven by their WorkerSignals (no on-entry action).
                P::Build => (LaunchSpec::None, false, false, None, None),
                // Review: the goal-review gate (opt-in) before delivery — launch a goal reviewer and,
                // when the per-goal involve gate pauses, withhold a blocking `GoalReview` gate +
                // GOAL_REVIEW (resolved via the deployed `involve_gate`; Deliver waits for the human
                // approval composed with the reviewer verdict). (Only entered when goal review is
                // configured + all beads are done.)
                P::Review => (
                    LaunchSpec::Role(AgentRole::Reviewer),
                    false,
                    false,
                    Some(C::GoalReview),
                    Some(InvolveMoment::GoalReview),
                ),
                // Deliver: gated by `when_to_involve_user_in_delivery` → DELIVERY.
                P::Deliver => (
                    LaunchSpec::None,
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
            LaunchSpec::Role(AgentRole::Scout)
        );
        assert!(PhaseAction::for_phase(LifecyclePhase::Setup).routes_worktree_setup);
        assert!(PhaseAction::for_phase(LifecyclePhase::Dispatch).dispatches_on_entry);
    }

    #[test]
    fn plan_launches_the_board_roster_and_review_a_single_reviewer() {
        // The Plan phase carries the whole board roster as data (no `if phase == Plan` branch);
        // Review still launches its single goal reviewer.
        assert_eq!(
            PhaseAction::for_phase(LifecyclePhase::Plan).launch_on_entry,
            LaunchSpec::Roster
        );
        assert_eq!(
            PhaseAction::for_phase(LifecyclePhase::Review).launch_on_entry,
            LaunchSpec::Role(AgentRole::Reviewer)
        );
        assert_eq!(LaunchSpecTag::ALL.len(), 3);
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
