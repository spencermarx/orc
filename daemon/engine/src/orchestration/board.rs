//! **The co-planning Architecture Board aggregate (Phase 3b).**
//!
//! On a goal's Plan phase a roster of board-member agents deliberate in their panes (launched at the
//! edge from `LaunchSpec::Roster` → `LaunchRoster`); the Captain reads their transcript output and
//! synthesizes a plan. Only the resulting `plan.json` crosses into this pure fold — as the typed
//! [`Plan`] payload of the engine-internal `PlanSynthesized`/`PlanEdited` events the edge produces
//! (no new `DomainSignal` arm). This module folds those into the present, the durable `GateKind::Plan`
//! withhold, the versioned re-spin loop, and the cap accounting for live members.
//!
//! The fold **holds** the plan and **owns** its version (mirroring the goal-review round), so a
//! stale-version `Approve` is a pure-fold rejection ([`super::gates::approve`]). Decomposition is an
//! **edge** expansion (`DecomposePlan`) because `CreateBead`'s id is minted store-side — the fold
//! hands over the held plan and decides the phase advance; the edge wires the dependency graph.

use orc_protocol::domain::{EntityRef, GateKind, GoalId, LifecyclePhase, Plan};

use crate::fold::EngineCommand;
use crate::phase_action::InvolveMoment;

use super::{config_for, involve_for_moment, set_goal_phase, withhold, OrchestrationState};

/// The board **PRESENTS**: the Captain synthesized a plan (the edge parsed `plan.json` on the
/// Captain's Plan-phase completion `WorkerSignal`). The fold **version-bumps + holds** the plan (its
/// `version` field is overwritten to the fold-authoritative value), writes the artifact, **reaps** the
/// deliberated board (clearing the cap count), and runs the present: if planning involvement pauses,
/// **withhold a durable `GateKind::Plan`** (surfacing `PLAN_REVIEW`); otherwise (YOLO) proceed
/// straight to decomposition + Dispatch with no withhold.
pub fn plan_synthesized(
    orch: &mut OrchestrationState,
    goal: GoalId,
    plan: Plan,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let (project, involve, plan) = {
        let Some(g) = orch.goals.get_mut(&goal) else {
            return vec![];
        };
        g.plan_version += 1;
        let mut plan = plan;
        plan.version = g.plan_version;
        g.plan = Some(plan.clone());
        // The bounded deliberation is over — reap the members and clear the cap count (identity-bearing
        // reap is the edge's, via `ReapBoard`; the fold tracks only the count).
        g.board_members_live = 0;
        (g.project.clone(), g.involve.clone(), plan)
    };
    let config = config_for(orch, &project);
    let on = EntityRef::Goal(goal.clone());
    let mut cmds = vec![
        EngineCommand::PlanArtifact {
            goal: goal.clone(),
            plan: plan.clone(),
        },
        EngineCommand::ReapBoard { goal: goal.clone() },
    ];
    if involve_for_moment(InvolveMoment::Plan, &involve, &config).pauses() {
        // Present for the user's review — a durable, restart-surviving `GateKind::Plan` withhold
        // surfaces `PLAN_REVIEW`; only `Approve{plan_version}` releases it (and decomposes).
        cmds.extend(withhold(orch, &project, GateKind::Plan, &on));
    } else {
        // YOLO (involve-off) — proceed to decomposition unsurfaced + advance to Dispatch.
        cmds.push(EngineCommand::DecomposePlan {
            goal: goal.clone(),
            plan,
        });
        cmds.push(set_goal_phase(&project, &goal, LifecyclePhase::Dispatch));
    }
    cmds
}

/// A direct user **edit** to the plan (the named edge producer re-read the on-disk plan): re-spin to a
/// **new version** and re-emit the artifact. Does **not** release the withheld Plan gate (a new
/// version makes any in-flight `Approve{old}` stale), and does not re-reap (the board was already
/// reaped at the present). Conversational feedback re-spins arrive instead as a fresh Captain
/// `PlanSynthesized` (the same bump path).
pub fn plan_edited(
    orch: &mut OrchestrationState,
    goal: GoalId,
    plan: Plan,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let Some(g) = orch.goals.get_mut(&goal) else {
        return vec![];
    };
    g.plan_version += 1;
    let mut plan = plan;
    plan.version = g.plan_version;
    g.plan = Some(plan.clone());
    vec![EngineCommand::PlanArtifact { goal, plan }]
}

/// The edge launched `count` board members onto the goal (the roster expansion result). Record the
/// count so the unified worker cap ([`super::dispatch::ready`]) measures the board against it.
pub fn board_launched(
    orch: &mut OrchestrationState,
    goal: GoalId,
    count: usize,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    if let Some(g) = orch.goals.get_mut(&goal) {
        g.board_members_live = count;
    }
    vec![]
}

/// A board member ended (Dead/reaped) mid-deliberation — the edge forked this from `AgentDead` for an
/// ephemeral `BoardMember`. It is an **exclusion**, not an escalation: a pure cap decrement that emits
/// **nothing** (no `safety_net`). The Captain synthesizes from the survivors; the count is
/// authoritatively re-zeroed at the present, so the saturating decrement cannot strand the cap.
pub fn board_member_ended(
    orch: &mut OrchestrationState,
    goal: GoalId,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    if let Some(g) = orch.goals.get_mut(&goal) {
        g.board_members_live = g.board_members_live.saturating_sub(1);
    }
    vec![]
}
