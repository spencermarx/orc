//! **Dispatch** — launch an engineer per ready bead under the per-project worker cap; beads beyond the
//! cap surface `CAPACITY` and stay queued. Under an Interactive posture a ready bead is withheld as a
//! `GateKind::Dispatch` gate before launching.

use orc_protocol::domain::{
    AgentRole, ConditionKind, DomainStatusKind, EntityRef, GateKind, ProjectId,
};

use crate::config::OrchestrationConfig;
use crate::fold::{EngineCommand, GitOp};

use super::{config_for, emit_condition, launch, withhold, OrchestrationState};

/// The **unified** count of active runs against a project (3b): engineers-on-beads PLUS live
/// co-planning board members PLUS each goal's live **Captain** inhabiting this project's goals — so a
/// deliberating board and the goal-orchestrator Captain count against the same per-project worker cap
/// (G1: "cap-counted like any run; one Captain per active goal is the intended topology"), and the
/// cap-subset behaviour has a real mechanism. A bead is active while dispatched/assigned OR holding a
/// withheld dispatch gate and not yet Done (a withheld gate holds its slot, so re-evaluation neither
/// double-withholds nor over-launches). A goal's Captain counts once its run is bound (`goal.run`).
pub(crate) fn active_runs(orch: &OrchestrationState, project: &ProjectId) -> usize {
    let bead_active = orch
        .beads
        .iter()
        .filter(|(id, b)| {
            b.project == *project
                && b.status != DomainStatusKind::Done
                && (b.dispatched
                    || b.assignee.is_some()
                    || orch
                        .withheld_gate(project, &EntityRef::Bead((*id).clone()))
                        .is_some())
        })
        .count();
    let goal_runs: usize = orch
        .goals
        .values()
        .filter(|g| g.project == *project)
        // board members deliberating + the Captain (bound run) inhabiting the goal.
        .map(|g| g.board_members_live + usize::from(g.run.is_some()))
        .sum();
    bead_active + goal_runs
}

/// Dispatch the deployed `ready` set under **this project's** worker cap (read from its resolved
/// `OrchestrationConfig` via `config_for` — one home, never a fleet singleton, so two projects with
/// different caps are each honored): launch an engineer per slot (the shell binds the run + assigns
/// the bead, feeding `BeadAssigned` back to confirm + trigger the brief); beads beyond the cap
/// surface `CAPACITY` and stay queued.
pub fn ready(
    orch: &mut OrchestrationState,
    project: ProjectId,
    beads: Vec<orc_protocol::domain::BeadId>,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    // 3c — the **scope-level budget circuit-breaker**, evaluated BEFORE the per-bead slot loop: while
    // an open `Escalation{cause:Budget}` is on this project or its workspace, dispatch emits **no new
    // launches** for the scope and returns early (Capacity-style). This **composes with** (does not
    // replace) M2's per-bead `GateKind::Dispatch` withhold below — the two are orthogonal (the budget
    // guard is a project/workspace circuit-breaker released autonomously by cost re-evaluation; the
    // dispatch gate is per-bead human approval). Already-running agents are unaffected. (This is the
    // real fix for the deployed no-op: `ready()` consulted no condition before 3c.)
    if orch.budget_paused(&project) {
        return vec![];
    }
    let config = config_for(orch, &project);
    let cap = config.max_workers as usize;
    // The dispatch gate (default Ask): under an Interactive posture a ready bead is **withheld** as a
    // `GateKind::Dispatch` gate before launching (the deployed Approve-dispatch requirement, wired).
    let dispatch_pauses = config.gate_pauses(config.gates.dispatch);
    let mut slots = cap.saturating_sub(active_runs(orch, &project));
    let mut cmds = vec![];
    let mut over_cap = false;
    for bead in beads {
        let on = EntityRef::Bead(bead.clone());
        // Skip anything already dispatched/assigned or already gate-withheld (idempotent re-eval).
        let already = orch
            .beads
            .get(&bead)
            .is_some_and(|b| b.dispatched || b.assignee.is_some())
            || orch.withheld_gate(&project, &on).is_some();
        if already {
            continue;
        }
        if slots == 0 {
            over_cap = true;
            break;
        }
        if dispatch_pauses {
            // Withhold the dispatch (no user-facing condition; reflected in the bead's read-model
            // state) — an explicit `Approve{on=bead}` later releases it and launches the engineer.
            cmds.extend(withhold(orch, &project, GateKind::Dispatch, &on));
        } else {
            cmds.extend(dispatch_bead(orch, &project, &bead, &config));
        }
        slots -= 1;
    }
    if over_cap {
        // Capacity is informational (FYI) — the remaining ready beads stay queued for the next wave.
        cmds.push(emit_condition(
            &project,
            ConditionKind::Capacity,
            EntityRef::Project(project.clone()),
            None,
        ));
    }
    cmds
}

/// Provision + launch one engineer onto a bead: mark it dispatched (the in-flight guard), provision
/// its worktree/branch off the goal branch BEFORE the launch (the shell records the identity; the
/// launch reads it as cwd), then launch. Shared by the wave (`ready`) and the dispatch-gate release.
pub(crate) fn dispatch_bead(
    orch: &mut OrchestrationState,
    project: &ProjectId,
    bead: &orc_protocol::domain::BeadId,
    config: &OrchestrationConfig,
) -> Vec<EngineCommand> {
    let goal = match orch.beads.get_mut(bead) {
        Some(b) => {
            b.dispatched = true;
            b.goal.clone()
        }
        None => return vec![],
    };
    vec![
        EngineCommand::Git(GitOp::CreateBeadWorktree {
            project: project.clone(),
            goal,
            bead: bead.clone(),
        }),
        launch(
            config.harness,
            AgentRole::Engineer,
            EntityRef::Bead(bead.clone()),
            format!("engineer for bead {}", bead.as_str()),
            None, // the engineer's brief rides its BeadAssigned (the one dispatch channel)
        ),
    ]
}
