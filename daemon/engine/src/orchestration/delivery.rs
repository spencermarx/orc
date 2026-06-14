//! **Goal completion + delivery** — when the last bead is Done, run the goal-review gate (opt-in)
//! before delivery, or skip to Deliver; the Deliver handler routes a configured pipeline to the
//! captain (never to main) or presents the branch for a human go-ahead (the durable `Delivery` gate).

use orc_protocol::domain::{
    BeadId, ConditionKind, DomainStatusKind, EntityRef, GateKind, GoalId, LifecyclePhase,
};

use crate::fold::EngineCommand;

use super::{
    config_for, delivery_brief, emit_condition, involve_gate, send_prompt, set_goal_phase,
    withhold, OrchestrationState,
};

/// When a bead reaches Done, check whether its goal is fully done; if so, run the goal-review gate
/// (opt-in) before delivery, or skip straight to Deliver. Emits only `SetGoalPhase`; the phase-entry
/// fold then performs that phase's data-driven action (Review → launch reviewer + GOAL_REVIEW; Deliver
/// → the delivery handler).
pub(crate) fn maybe_complete_goal(
    orch: &mut OrchestrationState,
    bead: &BeadId,
) -> Vec<EngineCommand> {
    let Some(b) = orch.beads.get(bead) else {
        return vec![];
    };
    let goal = b.goal.clone();
    let project = b.project.clone();
    let all_done = orch
        .beads
        .values()
        .filter(|x| x.goal == goal)
        .all(|x| x.status == DomainStatusKind::Done);
    if !all_done {
        return vec![];
    }
    let Some(g) = orch.goals.get(&goal) else {
        return vec![];
    };
    if g.delivered || matches!(g.phase, LifecyclePhase::Review | LifecyclePhase::Deliver) {
        return vec![]; // already gating/delivering — don't re-trigger
    }
    let config = config_for(orch, &project);
    // Goal review gates delivery: configured → Review; else (None = the typed skip) straight to
    // Deliver.
    let next = if config.goal_review.is_some() {
        LifecyclePhase::Review
    } else {
        LifecyclePhase::Deliver
    };
    vec![set_goal_phase(&project, &goal, next)]
}

/// The Deliver phase's on-entry handler (invoked from the generic phase-entry path when the descriptor's
/// condition is `Delivery`). A configured pipeline runs directly (routed to the captain, never parsed);
/// an empty setting presents the goal branch (DELIVERY). **Never merges to main** (no such command
/// exists). Auto-completes only when configured *and* delivery involvement is opted out; otherwise it
/// awaits a human go-ahead (`Approve`). A completed delivery emits GOAL_COMPLETE.
pub(crate) fn deliver(orch: &mut OrchestrationState, goal: &GoalId) -> Vec<EngineCommand> {
    let Some(g) = orch.goals.get(goal) else {
        return vec![];
    };
    let project = g.project.clone();
    let on = EntityRef::Goal(goal.clone());
    if g.delivered || orch.withheld_gate(&project, &on).is_some() {
        return vec![];
    }
    let delivery_override = g.involve.delivery.clone();
    let config = config_for(orch, &project);
    let auto = config.delivery.is_some()
        && !involve_gate(delivery_override.as_ref(), &config.involve_in_delivery).pauses();
    if auto {
        // Configured + opted out → execute now (route the pipeline to the captain) + complete.
        execute_delivery(orch, goal)
    } else {
        // Present for the user's go-ahead: withhold a DURABLE `GateKind::Delivery` gate (which surfaces
        // the paired DELIVERY condition; main untouched), then await `Approve` — the generic release
        // resolves the condition (the deployed open-DELIVERY leak fix).
        withhold(orch, &project, GateKind::Delivery, &on)
    }
}

/// Execute delivery: route the configured pipeline to the captain (verbatim — never parsed), then emit
/// GOAL_COMPLETE (FYI), distinct from the DELIVERY go-ahead. Sets the goal delivered (one completion).
pub(crate) fn execute_delivery(orch: &mut OrchestrationState, goal: &GoalId) -> Vec<EngineCommand> {
    let Some(g) = orch.goals.get(goal) else {
        return vec![];
    };
    if g.delivered {
        return vec![];
    }
    let project = g.project.clone();
    let run = g.run.clone();
    let config = config_for(orch, &project);
    let on = EntityRef::Goal(goal.clone());
    let mut cmds = vec![];
    if let Some(delivery) = &config.delivery {
        if let Some(run) = run {
            // Route the delivery pipeline to the captain to execute directly (never to main).
            cmds.push(send_prompt(&run, delivery_brief(delivery.text())));
        }
    }
    if !orch.is_open(&project, ConditionKind::GoalComplete, &on) {
        cmds.push(emit_condition(
            &project,
            ConditionKind::GoalComplete,
            on,
            None,
        ));
    }
    if let Some(g) = orch.goals.get_mut(goal) {
        g.delivered = true;
    }
    cmds
}
