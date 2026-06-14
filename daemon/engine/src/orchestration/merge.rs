//! **Git outcomes** — the fold-facing results of an approved bead's ff-merge and of a rebase: Merged →
//! Done; a clean divergence → rebase; a true conflict → spawn the conflict-resolver agent.

use orc_protocol::domain::{AgentRole, BeadId, DomainStatusKind, EntityRef};

use crate::fold::{EngineCommand, GitOp, MergeAttempt};

use super::{config_for, launch, set_bead_status, OrchestrationState};

/// The fold-facing outcome of an approved bead's ff-merge: Merged → mark Done (wave + goal-gate follow);
/// a clean divergence → rebase; a true conflict → spawn the resolver agent.
pub fn merge_outcome(
    orch: &mut OrchestrationState,
    bead: BeadId,
    outcome: MergeAttempt,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let Some(b) = orch.beads.get(&bead) else {
        return vec![];
    };
    let project = b.project.clone();
    let goal = b.goal.clone();
    let config = config_for(orch, &project);
    match outcome {
        MergeAttempt::Merged => {
            if let Some(b) = orch.beads.get_mut(&bead) {
                b.merged = true;
            }
            // The store already recorded merged_sha; mark Done (its activity drives the wave + goal gate).
            vec![set_bead_status(&project, &bead, DomainStatusKind::Done)]
        }
        MergeAttempt::Diverged { conflict: false } => {
            // A clean divergence — the engine's decision is to rebase, then retry the ff-merge.
            vec![EngineCommand::Git(GitOp::Rebase {
                project,
                goal,
                bead,
            })]
        }
        MergeAttempt::Diverged { conflict: true } => {
            // A true conflict — spawn the conflict-resolver agent (never a silent human git handoff).
            if let Some(b) = orch.beads.get_mut(&bead) {
                b.resolving_conflict = true;
            }
            vec![launch(
                config.harness,
                AgentRole::ConflictResolver,
                EntityRef::Bead(bead.clone()),
                format!("conflict-resolver for bead {}", bead.as_str()),
                None,
            )]
        }
    }
}

/// The outcome of a rebase the shell performed: clean → retry the ff-merge; a conflict surfaced by the
/// rebase → spawn the resolver agent.
pub fn rebased(
    orch: &mut OrchestrationState,
    bead: BeadId,
    ok: bool,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let Some(b) = orch.beads.get(&bead) else {
        return vec![];
    };
    let project = b.project.clone();
    let goal = b.goal.clone();
    let config = config_for(orch, &project);
    if ok {
        vec![EngineCommand::Git(GitOp::FfMerge {
            project,
            goal,
            bead,
        })]
    } else {
        if let Some(b) = orch.beads.get_mut(&bead) {
            b.resolving_conflict = true;
        }
        vec![launch(
            config.harness,
            AgentRole::ConflictResolver,
            EntityRef::Bead(bead.clone()),
            format!("conflict-resolver for bead {}", bead.as_str()),
            None,
        )]
    }
}
