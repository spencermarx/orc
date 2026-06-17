//! **Hydration (the restart rebuild)** — `add-restart-and-resume-continuity` reconstructs the
//! orchestration state at boot from the **durable system of record** (the authoritative columns + open
//! conditions + withheld gates + M2's goal-review round), NOT by replaying the activity log through the
//! live fold. These are plain constructors over typed data the shell reads at the edge — no I/O enters
//! the engine, and they emit no commands (the fold judgment is untouched; hydration only seeds state).

use orc_protocol::domain::{
    BeadId, ConditionCause, ConditionKind, DomainStatusKind, EntityRef, GateKind, GoalId,
    InvolveOverrides, LifecyclePhase, Plan, ProjectId, RunId, WorkspaceId,
};

use super::{BeadOrch, GoalOrch, OrchestrationState, ProjectOrch};

impl OrchestrationState {
    /// Reconstruct goals/beads + the per-project open-condition and withheld-gate projections from
    /// the durable record. Projects must already be [`configure`](Self::configure)d (the config
    /// slice is re-resolved at boot before hydration). Replaces any existing goals/beads/projections
    /// (a clean rebuild). The fleet-dependent postures a live worker implies (a captain's run, a
    /// resolving conflict, a crash-window assignment) are applied separately by the fleet reconcile.
    pub fn hydrate(&mut self, h: Hydration) {
        for hg in h.goals {
            self.goals.insert(
                hg.id,
                GoalOrch {
                    project: hg.project,
                    name: hg.name,
                    planning_seed: hg.planning_seed,
                    phase: hg.phase,
                    involve: hg.involve,
                    run: hg.run,
                    goal_review_round: hg.goal_review_round,
                    goal_review_verdict_passed: hg.goal_review_verdict_passed,
                    delivered: hg.delivered,
                    // 3b: the durable plan VALUE lives in `plan.json` on disk — the shell reads it into
                    // `HydratedGoal.plan`/`plan_version` ONLY when a withheld `GateKind::Plan` survived
                    // the restart (so the gate and the fold version agree without re-deliberation);
                    // otherwise `None`/0 and Plan re-entry re-spins the board.
                    plan: hg.plan,
                    plan_version: hg.plan_version,
                    // Board deliberation state is NOT persisted (continuity's contract) — a restart
                    // reaps the members + re-enters Plan, rebuilding the count from 0.
                    board_members_live: 0,
                },
            );
        }
        for hb in h.beads {
            self.beads.insert(
                hb.id,
                BeadOrch {
                    project: hb.project,
                    goal: hb.goal,
                    title: hb.title,
                    description: hb.description,
                    acceptance_criteria: hb.acceptance_criteria,
                    status: hb.status,
                    assignee: hb.assignee,
                    merged: hb.merged,
                    dispatched: hb.dispatched,
                    review_round: hb.review_round,
                    resolving_conflict: hb.resolving_conflict,
                },
            );
        }
        // 3c — restore each project's workspace, so the budget circuit-breaker can check a
        // workspace-scoped cap against the project's `ready()` (config-resolution seeds the system
        // workspace; this learns the real one before any boot `EvaluateReady`).
        // Enrich only projects already present in the read model with their workspace — never fabricate
        // an empty `ProjectOrch` for an activity-less project (configure() seeds every real project at
        // boot; the conditions/gates loops below create any other project that carries durable state),
        // so "rebuild == live fold" holds.
        for (project, workspace) in h.projects {
            if let Some(p) = self.projects.get_mut(&project) {
                p.workspace = workspace;
            }
        }
        // 3c — collect the open budget escalations as we rebuild the open-condition projection, so the
        // circuit-breaker is paused at boot before the first `EvaluateReady` (no separate step).
        let mut budget_scopes: Vec<EntityRef> = Vec::new();
        for (project, kind, on, cause) in h.conditions {
            if kind == ConditionKind::Escalation && cause == Some(ConditionCause::Budget) {
                budget_scopes.push(on.clone());
            }
            let p = self
                .projects
                .entry(project)
                .or_insert_with(|| ProjectOrch::new_with_config(Default::default()));
            if !p.open.iter().any(|(k, e)| *k == kind && *e == on) {
                p.open.push((kind, on));
            }
        }
        for s in budget_scopes {
            if !self.open_budget_scopes.contains(&s) {
                self.open_budget_scopes.push(s);
            }
        }
        for (project, kind, on) in h.gates {
            let p = self
                .projects
                .entry(project)
                .or_insert_with(|| ProjectOrch::new_with_config(Default::default()));
            p.withheld.retain(|(_, e)| *e != on);
            p.withheld.push((kind, on));
        }
    }

    /// Restore a goal's captain run (the delivery-pipeline recipient) — a live captain rediscovered
    /// by the fleet reconcile (the fold normally learns this from the captain's first signal).
    pub fn set_goal_run(&mut self, goal: &GoalId, run: RunId) {
        if let Some(g) = self.goals.get_mut(goal) {
            g.run = Some(run);
        }
    }

    /// Restore a bead's **resolving-conflict** posture — a live conflict-resolver rediscovered by the
    /// fleet reconcile (this state is pure fold-local — set in `merge_outcome` — so it is rebuilt
    /// from the live run's role, not a durable column).
    pub fn set_resolving_conflict(&mut self, bead: &BeadId) {
        if let Some(b) = self.beads.get_mut(bead) {
            b.resolving_conflict = true;
        }
    }
}

/// The typed hydration input — the durable system of record reconstructed as **data** by the shell
/// (no I/O in the engine). Built at boot from the authoritative columns + open conditions + withheld
/// gates; consumed by [`OrchestrationState::hydrate`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hydration {
    /// Each project's workspace (3c) — restores `ProjectOrch.workspace` so the budget circuit-breaker
    /// can check a workspace-scoped cap.
    pub projects: Vec<(ProjectId, WorkspaceId)>,
    pub goals: Vec<HydratedGoal>,
    pub beads: Vec<HydratedBead>,
    /// Open conditions as `(project, kind, entity, cause)` — the `open` projection (3c adds the typed
    /// `cause`, so an open budget `Escalation` rehydrates the circuit-breaker before any `EvaluateReady`).
    pub conditions: Vec<(ProjectId, ConditionKind, EntityRef, Option<ConditionCause>)>,
    /// Withheld gates as `(project, kind, entity)` — the `withheld` projection (M2's durable record).
    pub gates: Vec<(ProjectId, GateKind, EntityRef)>,
}

/// One goal's durable state, reconstructed at boot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HydratedGoal {
    pub id: GoalId,
    pub project: ProjectId,
    pub name: String,
    /// The goal's planning seed (BF-2), restored from the durable `goal.planning_seed` column —
    /// distinct from `name`; `None` is the valid Draft state.
    pub planning_seed: Option<String>,
    pub phase: LifecyclePhase,
    pub involve: InvolveOverrides,
    pub goal_review_round: u32,
    pub goal_review_verdict_passed: bool,
    pub delivered: bool,
    pub run: Option<RunId>,
    /// The co-planning plan (3b), read from `plan.json` on disk by the shell **only** when a withheld
    /// `GateKind::Plan` survived the restart; otherwise `None` (Plan re-entry re-deliberates).
    pub plan: Option<Plan>,
    /// The fold-authoritative plan version paired with [`Self::plan`] (0 when no plan is hydrated).
    pub plan_version: u32,
}

/// One bead's durable state, reconstructed at boot. `dispatched` is the in-flight guard (assignee
/// present, or a live engineer the fleet reconcile completes); `resolving_conflict` is restored from
/// a live conflict-resolver, not a durable column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HydratedBead {
    pub id: BeadId,
    pub project: ProjectId,
    pub goal: GoalId,
    pub title: String,
    pub description: String,
    pub acceptance_criteria: String,
    pub status: DomainStatusKind,
    pub assignee: Option<RunId>,
    pub merged: bool,
    pub dispatched: bool,
    pub review_round: u32,
    pub resolving_conflict: bool,
}
