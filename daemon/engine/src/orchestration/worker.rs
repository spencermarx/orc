//! **WorkerSignal ingestion (the keystone)** — both supervision tiers from one definition. A worker
//! signal is keyed only by the entity it inhabits; the tier (engineer↔captain vs captain↔project) is
//! derived from that entity's kind, never a per-tier branch (ADR-004).

use orc_protocol::domain::{
    AgentRole, BeadId, ConditionKind, DomainStatusKind, EntityRef, FoundKind, GoalId,
    LifecyclePhase, ProjectId, RunId, WorkerSignal,
};

use crate::fold::{EngineCommand, GitOp};

use super::{
    config_for, create_bead, emit_condition, launch, review_brief, safety_net, set_bead_status,
    set_goal_phase, OrchestrationState, SafetyTrigger,
};

/// Fold a worker's [`WorkerSignal`], keyed by the entity it inhabits. The tier (engineer↔captain vs
/// captain↔project) is **derived from the entity kind** — one definition, no per-tier branch. Every
/// variant has a defined effect (exhaustive, no catch-all).
pub fn worker(
    orch: &mut OrchestrationState,
    run: RunId,
    on: EntityRef,
    signal: WorkerSignal,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    match on.clone() {
        EntityRef::Bead(bead) => bead_signal(orch, run, bead, signal),
        // A captain is a supervised worker of its project orchestrator, folded by the SAME machinery.
        EntityRef::Goal(goal) => goal_signal(orch, run, goal, signal),
        // Workspace/Project-level workers (e.g. the project orchestrator) only surface conditions.
        EntityRef::Workspace(_) | EntityRef::Project(_) => other_signal(orch, on, signal),
    }
}

/// An engineer's signal on its bead (the `EngineerUnderCaptain` tier).
fn bead_signal(
    orch: &mut OrchestrationState,
    _run: RunId,
    bead: BeadId,
    signal: WorkerSignal,
) -> Vec<EngineCommand> {
    let Some(b) = orch.beads.get(&bead) else {
        return vec![];
    };
    let project = b.project.clone();
    let goal = b.goal.clone();
    let resolving = b.resolving_conflict;
    let config = config_for(orch, &project);
    match signal {
        // Active progress — recorded by liveness; no orchestration command.
        WorkerSignal::Working => vec![],
        // Done (or explicit review request): enter the always-on dev review.
        WorkerSignal::NeedsReview | WorkerSignal::Completed => {
            if resolving {
                // The conflict-resolver settled the merge → retry the ff-merge (it was a true conflict).
                if let Some(b) = orch.beads.get_mut(&bead) {
                    b.resolving_conflict = false;
                }
                vec![EngineCommand::Git(GitOp::FfMerge {
                    project,
                    goal,
                    bead,
                })]
            } else {
                enter_dev_review(orch, &project, &bead, &config)
            }
        }
        // A question the engineer cannot proceed without → QUESTION through the safety net.
        WorkerSignal::Question { text } => {
            let mut cmds = vec![set_bead_status(&project, &bead, DomainStatusKind::Question)];
            if !orch.is_open(
                &project,
                ConditionKind::Question,
                &EntityRef::Bead(bead.clone()),
            ) {
                cmds.extend(safety_net(
                    &project,
                    &EntityRef::Bead(bead.clone()),
                    SafetyTrigger::Question { text },
                ));
            }
            cmds
        }
        // Blocked → BLOCKED through the safety net (always surfaces, even under YOLO).
        WorkerSignal::Blocked { reason } => {
            if resolving {
                // The conflict-resolver could not settle the merge → escalate (unsettled).
                if let Some(b) = orch.beads.get_mut(&bead) {
                    b.resolving_conflict = false;
                }
                return safety_net(
                    &project,
                    &EntityRef::Bead(bead.clone()),
                    SafetyTrigger::ConflictUnsettled,
                );
            }
            let mut cmds = vec![set_bead_status(&project, &bead, DomainStatusKind::Blocked)];
            if !orch.is_open(
                &project,
                ConditionKind::Blocked,
                &EntityRef::Bead(bead.clone()),
            ) {
                cmds.extend(safety_net(
                    &project,
                    &EntityRef::Bead(bead.clone()),
                    SafetyTrigger::Blocked { reason },
                ));
            }
            cmds
        }
        // A discovery: out-of-scope → a new bead + escalate; a plan issue → re-plan.
        WorkerSignal::Found { kind, detail } => found(orch, &project, &goal, &bead, kind, detail),
    }
}

/// A captain's signal on its goal (the `CaptainUnderProject` tier) — the same review/escalation
/// machinery one level up.
fn goal_signal(
    orch: &mut OrchestrationState,
    run: RunId,
    goal: GoalId,
    signal: WorkerSignal,
) -> Vec<EngineCommand> {
    let Some(g) = orch.goals.get_mut(&goal) else {
        return vec![];
    };
    // Learn the captain's run from its signals (the recipient of the routed delivery pipeline).
    g.run = Some(run);
    let project = g.project.clone();
    let on = EntityRef::Goal(goal.clone());
    match signal {
        WorkerSignal::Working => vec![],
        // The goal reports done upward — the project orchestrator surfaces completion (FYI).
        WorkerSignal::NeedsReview | WorkerSignal::Completed => {
            if !orch.is_open(&project, ConditionKind::GoalComplete, &on) {
                vec![emit_condition(
                    &project,
                    ConditionKind::GoalComplete,
                    on,
                    None,
                )]
            } else {
                vec![]
            }
        }
        WorkerSignal::Question { text } => {
            if orch.is_open(&project, ConditionKind::Question, &on) {
                vec![]
            } else {
                safety_net(&project, &on, SafetyTrigger::Question { text })
            }
        }
        WorkerSignal::Blocked { reason } => {
            if orch.is_open(&project, ConditionKind::Blocked, &on) {
                vec![]
            } else {
                safety_net(&project, &on, SafetyTrigger::Blocked { reason })
            }
        }
        WorkerSignal::Found { detail, .. } => {
            // A goal-level plan issue invalidates the plan and re-enters Plan.
            let mut cmds = vec![emit_condition(
                &project,
                ConditionKind::PlanInvalidated,
                on.clone(),
                Some(detail),
            )];
            cmds.push(set_goal_phase(&project, &goal, LifecyclePhase::Plan));
            cmds
        }
    }
}

/// A workspace/project-level worker signal — surface a question/block/escalation; progress is a no-op.
fn other_signal(
    orch: &OrchestrationState,
    on: EntityRef,
    signal: WorkerSignal,
) -> Vec<EngineCommand> {
    let project = match &on {
        EntityRef::Project(p) => p.clone(),
        _ => return vec![],
    };
    match signal {
        WorkerSignal::Working | WorkerSignal::NeedsReview | WorkerSignal::Completed => vec![],
        WorkerSignal::Question { text }
            if !orch.is_open(&project, ConditionKind::Question, &on) =>
        {
            safety_net(&project, &on, SafetyTrigger::Question { text })
        }
        WorkerSignal::Blocked { reason }
            if !orch.is_open(&project, ConditionKind::Blocked, &on) =>
        {
            safety_net(&project, &on, SafetyTrigger::Blocked { reason })
        }
        WorkerSignal::Found { detail, .. } => {
            safety_net(&project, &on, SafetyTrigger::OutOfScope { detail })
        }
        _ => vec![],
    }
}

/// Out-of-scope → create a bead for the new work + escalate (the safety net); a plan issue →
/// PLAN_INVALIDATED + re-enter Plan (the board re-engages, 3b).
fn found(
    orch: &OrchestrationState,
    project: &ProjectId,
    goal: &GoalId,
    bead: &BeadId,
    kind: FoundKind,
    detail: String,
) -> Vec<EngineCommand> {
    match kind {
        FoundKind::OutOfScope => {
            let mut cmds = vec![create_bead(project, goal, detail.clone(), detail.clone())];
            cmds.extend(safety_net(
                project,
                &EntityRef::Bead(bead.clone()),
                SafetyTrigger::OutOfScope { detail },
            ));
            cmds
        }
        FoundKind::PlanIssue => {
            let on = EntityRef::Goal(goal.clone());
            let mut cmds = vec![];
            if !orch.is_open(project, ConditionKind::PlanInvalidated, &on) {
                cmds.push(emit_condition(
                    project,
                    ConditionKind::PlanInvalidated,
                    on,
                    Some(detail),
                ));
            }
            cmds.push(set_goal_phase(project, goal, LifecyclePhase::Plan));
            cmds
        }
    }
}

/// Enter the always-on dev review: move the bead to Reviewing (the store increments the authoritative
/// round) and launch an ephemeral reviewer whose **kickoff brief** carries the routed
/// `review_instructions` (delivered readiness-gated right after the spawn — without it a real
/// reviewer would park at its prompt forever). The review gate (`ask_before_reviewing`, default
/// auto) does not block the always-on dev review.
fn enter_dev_review(
    orch: &OrchestrationState,
    project: &ProjectId,
    bead: &BeadId,
    config: &crate::config::OrchestrationConfig,
) -> Vec<EngineCommand> {
    let _ = orch;
    vec![
        set_bead_status(project, bead, DomainStatusKind::Reviewing),
        launch(
            config.harness,
            AgentRole::Reviewer,
            EntityRef::Bead(bead.clone()),
            format!("reviewer for bead {}", bead.as_str()),
            Some(review_brief(config)),
        ),
    ]
}
