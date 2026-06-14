//! The **bounded review loop** — both tiers (dev review on a bead, goal review on a goal), each
//! round-bound (a verdict for a superseded round is dropped), each escalating exactly once at the cap.

use orc_protocol::domain::{
    AgentCommand, BeadId, CommandKind, DomainStatusKind, EntityRef, GateKind, GoalId,
    LifecyclePhase, RunId,
};

use crate::fold::{EngineCommand, GitOp, ReviewVerdict};

use super::{
    config_for, corrective_brief, corrective_title, create_bead, feedback_brief, safety_net,
    send_prompt, set_bead_status, set_goal_phase, withhold, OrchestrationState, SafetyTrigger,
};

/// Fold a reviewer's verdict, with the **producing run** (the ephemeral reviewer it consumes). The
/// orchestrator (this fold) decides the mechanical outcome; the reviewer never gates the merge. A
/// bead verdict carries the round **bound at the reviewer's spawn**; a goal verdict uses the
/// engine-tracked goal round.
pub fn reviewed(
    orch: &mut OrchestrationState,
    run: RunId,
    on: EntityRef,
    verdict: ReviewVerdict,
    round: u32,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    match on {
        EntityRef::Bead(bead) => dev_reviewed(orch, run, bead, verdict, round),
        EntityRef::Goal(goal) => goal_reviewed(orch, goal, verdict, round),
        EntityRef::Workspace(_) | EntityRef::Project(_) => vec![],
    }
}

/// A dev-review verdict for a bead. A verdict whose spawn-bound round ≠ the current round is
/// **dropped** (stale — it can never merge the wrong round; the shell logs the drop). Approve →
/// (merge-gated) ff-merge; ChangesRequested → feedback + reset to Building, until the bound round
/// hits the cap → escalate exactly once. Either verdict **consumes** the ephemeral reviewer run
/// that produced it: it is reaped via the deployed Halt path (zero-problematic-state — no leaked
/// round-N reviewer lingering into round N+1, no spurious staleness from a parked idle pane).
fn dev_reviewed(
    orch: &mut OrchestrationState,
    run: RunId,
    bead: BeadId,
    verdict: ReviewVerdict,
    round: u32,
) -> Vec<EngineCommand> {
    let Some(b) = orch.beads.get(&bead) else {
        return vec![];
    };
    if round != b.review_round {
        // Stale: the round advanced past the one this reviewer was spawned to judge. Drop — emit
        // nothing (the edge logs it; the one-verdict-per-run guard already absorbed re-deliveries).
        return vec![];
    }
    let project = b.project.clone();
    let goal = b.goal.clone();
    let config = config_for(orch, &project);
    // The verdict consumes its reviewer: reap the ephemeral run through the existing Halt path.
    let reap_reviewer = EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::Halt {
        run: run.clone(),
    }));
    match verdict {
        ReviewVerdict::Approved => {
            // The merge gate consults the posture: YOLO/auto ff-merges; Interactive/ask withholds the
            // ff-merge as a DURABLE `GateKind::Merge` gate until an explicit Approve releases it (the
            // record survives a restart — the deployed in-memory bool was lost on restart, stranding
            // the bead in Reviewing with a no-op Approve).
            if config.gate_pauses(config.gates.merge) {
                let mut cmds = vec![reap_reviewer];
                cmds.extend(withhold(
                    orch,
                    &project,
                    GateKind::Merge,
                    &EntityRef::Bead(bead.clone()),
                ));
                cmds
            } else {
                vec![
                    reap_reviewer,
                    EngineCommand::Git(GitOp::FfMerge {
                        project,
                        goal,
                        bead,
                    }),
                ]
            }
        }
        ReviewVerdict::ChangesRequested { feedback } => {
            let mut cmds = vec![reap_reviewer];
            if round >= config.max_review_rounds {
                // Bounded: rounds exhausted → escalate exactly once (the single transition guarantees it).
                cmds.extend(safety_net(
                    &project,
                    &EntityRef::Bead(bead.clone()),
                    SafetyTrigger::MaxRounds,
                ));
            } else {
                // Deliver the feedback down-channel and reset the worker so the loop CLOSES.
                if let Some(assignee) = orch.beads.get(&bead).and_then(|b| b.assignee.clone()) {
                    cmds.push(send_prompt(&assignee, feedback_brief(&feedback)));
                }
                cmds.push(set_bead_status(&project, &bead, DomainStatusKind::Building));
            }
            cmds
        }
    }
}

/// A goal-review verdict, **round-bound** at the goal-tier (the goal reviewer's spawn binds to the
/// authoritative `goal_review.round`). A verdict for a superseded round is dropped (stale), mirroring
/// `dev_reviewed`. Pass → **composed** with the human gate: if a `GoalReview` gate is still withheld
/// (the human is involved), record the verdict pass and wait for the human `Approve`; otherwise
/// (`never`) advance straight to Deliver. Fail → corrective beads + back to Dispatch, until the
/// authoritative round hits the cap → escalate.
fn goal_reviewed(
    orch: &mut OrchestrationState,
    goal: GoalId,
    verdict: ReviewVerdict,
    round: u32,
) -> Vec<EngineCommand> {
    let Some(g) = orch.goals.get(&goal) else {
        return vec![];
    };
    // Stale: the round advanced past the one this reviewer was spawned to judge — drop (the producer
    // already drops on the authoritative column; this is the read-model guard, like `dev_reviewed`).
    if round != g.goal_review_round {
        return vec![];
    }
    let project = g.project.clone();
    let on = EntityRef::Goal(goal.clone());
    let config = config_for(orch, &project);
    match verdict {
        ReviewVerdict::Approved => {
            if orch.withheld_gate(&project, &on).is_some() {
                // The human is involved (the GoalReview gate is still withheld) — record the verdict
                // half of the composed gate and wait for the human `Approve` (no double-advance).
                if let Some(g) = orch.goals.get_mut(&goal) {
                    g.goal_review_verdict_passed = true;
                }
                vec![]
            } else {
                // `never` (or the human already released) — advance on the reviewer's approved verdict
                // (delivery never precedes a goal-review pass).
                vec![set_goal_phase(&project, &goal, LifecyclePhase::Deliver)]
            }
        }
        ReviewVerdict::ChangesRequested { feedback } => {
            if round >= config.max_goal_rounds {
                safety_net(&project, &on, SafetyTrigger::MaxRounds)
            } else {
                // Corrective beads embed the routed feedback hook; re-dispatch, then re-review.
                vec![
                    create_bead(
                        &project,
                        &goal,
                        corrective_title(&feedback),
                        corrective_brief(&feedback, &config),
                    ),
                    set_goal_phase(&project, &goal, LifecyclePhase::Dispatch),
                ]
            }
        }
    }
}
