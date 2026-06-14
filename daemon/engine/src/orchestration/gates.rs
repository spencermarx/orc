//! **Gate release + down-channel + escalation entrypoints** — the generic human `Approve` release (one
//! withheld gate per entity, performs the gated effect), the `ProvideAnswer` resume that closes a
//! QUESTION/BLOCKED loop, and the Dead/budget safety-net entrypoints (every escalation through the one
//! chokepoint).

use orc_protocol::domain::{
    AutoResolveTrigger, DomainStatusKind, EntityRef, GateKind, LifecyclePhase, ProjectId, RunId,
};

use crate::fold::{EngineCommand, GitOp};

use super::delivery::execute_delivery;
use super::dispatch::dispatch_bead;
use super::{
    config_for, project_of, release_gate_cmds, resolve_condition, safety_net, send_prompt,
    set_bead_status, set_goal_phase, status_of, OrchestrationState, SafetyTrigger,
};

/// A Dead (respawn-exhausted) worker → escalate through the chokepoint; the worktree is **never**
/// auto-torn-down (the fold emits no Reap/teardown for a Dead agent).
pub fn agent_dead(
    orch: &OrchestrationState,
    _run: RunId,
    on: EntityRef,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let project = project_of(orch, &on);
    safety_net(&project, &on, SafetyTrigger::Dead)
}

/// A budget-cap crossing (3c) → escalate through the **same** chokepoint as every other escalation
/// (emitting `Escalation{cause:Budget}` on the scope; the fold's read model then opens the scope's
/// circuit-breaker, which `ready()` consults).
pub fn budget_exceeded(
    _orch: &OrchestrationState,
    project: ProjectId,
    on: EntityRef,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    safety_net(&project, &on, SafetyTrigger::Budget)
}

/// The **autonomous** budget un-pause (3c): cost re-evaluated spend under the cap → resolve the scope's
/// budget `Escalation` via its `EscalationHandled` trigger (the same key the `Escalation` descriptor
/// auto-resolves on), lifting the circuit-breaker. **Never** a human `Approve`. Idempotent (a resolve
/// for a scope with no open budget escalation is a no-op at the store).
pub fn budget_cleared(
    _orch: &OrchestrationState,
    project: ProjectId,
    on: EntityRef,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    vec![resolve_condition(
        &project,
        AutoResolveTrigger::EscalationHandled,
        on,
    )]
}

/// `ProvideAnswer`: deliver an answer/unblock to the worker, resolve its open QUESTION/BLOCKED, and
/// resume it to Building so the loop **closes** (the v1 unanswered/stuck antidote).
pub fn resume(
    orch: &mut OrchestrationState,
    run: RunId,
    on: EntityRef,
    text: String,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let project = project_of(orch, &on);
    let trigger = match status_of(orch, &on) {
        Some(DomainStatusKind::Blocked) => AutoResolveTrigger::BlockerCleared,
        _ => AutoResolveTrigger::AnswerProvided,
    };
    let mut cmds = vec![
        send_prompt(&run, text),
        resolve_condition(&project, trigger, on.clone()),
    ];
    if let EntityRef::Bead(bead) = &on {
        cmds.push(set_bead_status(&project, bead, DomainStatusKind::Building));
    }
    cmds
}

/// The **generic gate release**: an explicit human `Approve{on}` releases the one withheld gate on
/// the entity (at most one) AND resolves its paired condition via the descriptor's auto-resolve
/// trigger (the leak fix), then performs the kind's gated effect — Dispatch → launch the engineer;
/// Merge → ff-merge; Delivery → execute the pipeline; GoalReview → advance to Deliver iff the
/// reviewer verdict has already passed (the composed gate). No withheld gate → a no-op.
pub fn approve(
    orch: &mut OrchestrationState,
    on: EntityRef,
    plan_version: Option<u32>,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let project = project_of(orch, &on);
    let Some(kind) = orch.withheld_gate(&project, &on) else {
        return vec![];
    };
    // 3b — a `GateKind::Plan` release is **version-bound**: the approval must name exactly the
    // fold-authoritative plan version, else it is a **stale** approval (the user approved a plan the
    // board has since re-spun) and is **rejected** — the gate is NOT released, no beads are created.
    // This is a pure-fold property (the held plan + the approved version), provable in a table test.
    if kind == GateKind::Plan {
        if let EntityRef::Goal(goal) = &on {
            let current = orch.goals.get(goal).map(|g| g.plan_version);
            if plan_version != current {
                return vec![];
            }
        }
    }
    // Release the gate + resolve its paired condition (computed before any further mutation).
    let mut cmds = release_gate_cmds(&project, kind, &on);
    match (kind, &on) {
        (GateKind::Dispatch, EntityRef::Bead(bead)) => {
            let config = config_for(orch, &project);
            cmds.extend(dispatch_bead(orch, &project, bead, &config));
        }
        (GateKind::Merge, EntityRef::Bead(bead)) => {
            if let Some(goal) = orch.beads.get(bead).map(|b| b.goal.clone()) {
                cmds.push(EngineCommand::Git(GitOp::FfMerge {
                    project: project.clone(),
                    goal,
                    bead: bead.clone(),
                }));
            }
        }
        (GateKind::Delivery, EntityRef::Goal(goal)) => {
            cmds.extend(execute_delivery(orch, goal));
        }
        (GateKind::GoalReview, EntityRef::Goal(goal)) => {
            // The human approved; advance only if the reviewer verdict has already passed (compose —
            // if the human approves first, the later passing verdict advances via `goal_reviewed`,
            // which now sees no withheld gate). No double-advance.
            if let Some(g) = orch.goals.get_mut(goal) {
                if g.goal_review_verdict_passed {
                    g.goal_review_verdict_passed = false;
                    cmds.push(set_goal_phase(&project, goal, LifecyclePhase::Deliver));
                }
            }
        }
        (GateKind::Plan, EntityRef::Goal(goal)) => {
            // 3b — the version-bound approval released the Plan gate (resolving PLAN_REVIEW above);
            // decompose from EXACTLY the approved, fold-held plan (the edge resolves keys → minted
            // BeadIds), then advance to Dispatch (its on-entry EvaluateReady waves the root beads).
            if let Some(plan) = orch.goals.get(goal).and_then(|g| g.plan.clone()) {
                cmds.push(EngineCommand::DecomposePlan {
                    goal: goal.clone(),
                    plan,
                });
                cmds.push(set_goal_phase(&project, goal, LifecyclePhase::Dispatch));
            }
        }
        // A gate kind on an unexpected entity class (unrepresentable on the live path) — release only.
        _ => {}
    }
    cmds
}
