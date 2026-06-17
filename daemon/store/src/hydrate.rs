//! **Boot hydration reads** — the durable system of record reconstructed as typed data for the
//! orchestration rebuild (`add-restart-and-resume-continuity`).
//!
//! The rebuild **hydrates** from the authoritative columns (projects/goals/beads, the bead + goal
//! review rounds, `merged_sha`, provision identity), the open `condition` rows, the withheld-gate
//! records (M2), and the `run_binding` (role/bound-round/verdict-produced) — it **never** replays
//! the activity log through the live fold (replay re-emits effects under fresh idempotency keys). The
//! fold stays pure: these reads run at the edge and the engine consumes the result as [`Hydration`]
//! data.

use orc_engine::{HydratedBead, HydratedGoal, Hydration};
use orc_protocol::domain::{
    AgentRole, DomainStatusKind, EntityRef, InvolveChoice, InvolveOverrides, LifecyclePhase,
    ProjectId, RunId,
};

use crate::enc::{dec, entity_from_parts};
use crate::{Db, Result};

/// The durable detail of one run binding — what the fleet reconcile reads to restore a live run's
/// in-flight posture (the `role` lets it tell an engineer from a conflict-resolver/reviewer/captain).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunBinding {
    pub entity: EntityRef,
    /// The role bound at spawn (`None` for a pre-v6 binding whose role was never recorded).
    pub role: Option<AgentRole>,
    pub bound_round: Option<u32>,
    pub verdict_produced: bool,
}

fn opt_involve(s: Option<String>) -> Result<Option<InvolveChoice>> {
    match s {
        None => Ok(None),
        Some(s) => Ok(Some(dec::<InvolveChoice>(&s)?)),
    }
}

impl Db {
    /// Reconstruct the full orchestration [`Hydration`] from the durable record across **every**
    /// project. Carries the durable values; the fleet-dependent postures a live worker implies (a
    /// captain's run, a resolving conflict, a crash-window assignment) are applied by the caller's
    /// fleet reconcile on top of this baseline.
    pub fn hydrate_orchestration(&self) -> Result<Hydration> {
        let mut hydration = Hydration::default();
        for project in self.projects()? {
            // 3c — restore the project→workspace mapping so the budget circuit-breaker can check a
            // workspace-scoped cap.
            hydration
                .projects
                .push((project.id.clone(), project.workspace.clone()));
            self.hydrate_project_goals(&project.id, &mut hydration)?;
            self.hydrate_project_beads(&project.id, &mut hydration)?;
            for (kind, on, cause) in self.open_conditions(&project.id)? {
                hydration
                    .conditions
                    .push((project.id.clone(), kind, on, cause));
            }
            for (kind, on) in self.withheld_gates(&project.id)? {
                hydration.gates.push((project.id.clone(), kind, on));
            }
        }
        Ok(hydration)
    }

    fn hydrate_project_goals(&self, project: &ProjectId, out: &mut Hydration) -> Result<()> {
        let mut stmt = self.conn.prepare(
            "SELECT g.id, g.name, g.phase, g.involve_plan, g.involve_goal_review, g.involve_delivery,
                    COALESCE(gr.round, 0), g.planning_seed
             FROM goal g LEFT JOIN goal_review gr ON gr.goal_id = g.id
             WHERE g.project_id = ?1 ORDER BY g.id",
        )?;
        #[allow(clippy::type_complexity)]
        let rows: Vec<(
            String,
            String,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            i64,
            Option<String>,
        )> = stmt
            .query_map([project.as_str()], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        for (id, name, phase, plan, goal_review, delivery, round, planning_seed) in rows {
            let goal_id = orc_protocol::domain::GoalId::new(&id);
            let phase = dec::<LifecyclePhase>(&phase)?;
            let round = round as u32;
            out.goals.push(HydratedGoal {
                id: goal_id.clone(),
                project: project.clone(),
                name,
                planning_seed,
                phase,
                involve: InvolveOverrides {
                    plan: opt_involve(plan)?,
                    goal_review: opt_involve(goal_review)?,
                    delivery: opt_involve(delivery)?,
                },
                goal_review_round: round,
                // The verdict half of the composed goal-review gate is derivable: the goal is in
                // Review and a goal reviewer bound to the current round has produced its verdict (a
                // ChangesRequested verdict would have moved the goal out of Review + bumped the round).
                goal_review_verdict_passed: matches!(phase, LifecyclePhase::Review)
                    && self.goal_verdict_claimed_at_round(&id, round)?,
                // Delivered ⇔ GOAL_COMPLETE was emitted for the goal (any state — emitted exactly once).
                delivered: self.goal_complete_emitted(&id)?,
                // The captain run (delivery recipient), from its durable binding (liveness is the
                // fleet reconcile's concern; the binding persists).
                run: self.captain_run_for_goal(&id)?,
                // 3b — the co-planning plan is NOT a store column: it lives in `plan.json` on disk.
                // The store hydrates `None`/0; the edge reads the file into these fields ONLY for a
                // goal whose durable `GateKind::Plan` survived the restart (board state is otherwise
                // not persisted — Plan re-entry re-deliberates).
                plan: None,
                plan_version: 0,
            });
        }
        Ok(())
    }

    fn hydrate_project_beads(&self, project: &ProjectId, out: &mut Hydration) -> Result<()> {
        let mut stmt = self.conn.prepare(
            "SELECT b.id, b.goal_id, b.title, b.description, b.acceptance_criteria, b.status,
                    b.assignee, b.merged_sha, COALESCE(br.round, 0)
             FROM bead b LEFT JOIN bead_review br ON br.bead_id = b.id
             WHERE b.project_id = ?1 ORDER BY b.id",
        )?;
        #[allow(clippy::type_complexity)]
        let rows: Vec<(
            String,
            String,
            String,
            String,
            String,
            String,
            Option<String>,
            Option<String>,
            i64,
        )> = stmt
            .query_map([project.as_str()], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        for (id, goal, title, description, acceptance, status, assignee, merged_sha, round) in rows
        {
            let assignee = assignee.map(RunId::new);
            out.beads.push(HydratedBead {
                id: orc_protocol::domain::BeadId::new(&id),
                project: project.clone(),
                goal: orc_protocol::domain::GoalId::new(&goal),
                title,
                description,
                acceptance_criteria: acceptance,
                status: dec::<DomainStatusKind>(&status)?,
                // The in-flight guard: an assigned bead is dispatched. A live engineer whose
                // assignment was lost to the spawn/assign crash window is completed by the fleet
                // reconcile (which marks it dispatched/assigned before any EvaluateReady).
                dispatched: assignee.is_some(),
                assignee,
                merged: merged_sha.is_some(),
                review_round: round as u32,
                // Restored from a live conflict-resolver by the fleet reconcile (pure fold-local state).
                resolving_conflict: false,
            });
        }
        Ok(())
    }

    /// The open conditions on a project, as `(kind, entity)` — the `open` projection input.
    #[allow(clippy::type_complexity)]
    pub fn open_conditions(
        &self,
        project: &ProjectId,
    ) -> Result<
        Vec<(
            orc_protocol::domain::ConditionKind,
            EntityRef,
            Option<orc_protocol::domain::ConditionCause>,
        )>,
    > {
        let mut stmt = self.conn.prepare(
            "SELECT kind, on_kind, on_id, cause FROM condition
             WHERE project_id = ?1 AND state = 'open' ORDER BY emitted_seq",
        )?;
        let rows: Vec<(String, String, String, Option<String>)> = stmt
            .query_map([project.as_str()], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<std::result::Result<_, _>>()?;
        rows.into_iter()
            .map(|(kind, on_kind, on_id, cause)| {
                Ok((
                    dec::<orc_protocol::domain::ConditionKind>(&kind)?,
                    entity_from_parts(&on_kind, &on_id)?,
                    cause
                        .map(|c| dec::<orc_protocol::domain::ConditionCause>(&c))
                        .transpose()?,
                ))
            })
            .collect()
    }

    /// The full durable detail of a run binding (for the fleet reconcile).
    pub fn run_binding(&self, run: &RunId) -> Result<Option<RunBinding>> {
        #[allow(clippy::type_complexity)]
        let row: Option<(String, String, Option<String>, Option<i64>, i64)> = self
            .conn
            .query_row(
                "SELECT entity_kind, entity_id, role, bound_round, verdict_produced
                 FROM run_binding WHERE run = ?1",
                [run.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })?;
        match row {
            None => Ok(None),
            Some((kind, id, role, bound_round, verdict_produced)) => Ok(Some(RunBinding {
                entity: entity_from_parts(&kind, &id)?,
                role: role.map(|r| dec::<AgentRole>(&r)).transpose()?,
                bound_round: bound_round.map(|r| r as u32),
                verdict_produced: verdict_produced != 0,
            })),
        }
    }

    /// Reviewer runs whose verdict was **claimed** (`verdict_produced=1`) but whose **outcome is
    /// absent** from the write model — the claim committed (durable) but the fold's outcome did not,
    /// so the bead is still `Reviewing` with **no valid outcome**: no merge intent (Approved → merge),
    /// no withheld merge gate (Approved → merge withheld under an Interactive gate), and no open
    /// escalation (max-rounds). A ChangesRequested outcome would have moved the bead to `Building`
    /// (excluded by the status filter); a completed merge to `Done`. The crash window the rebuild
    /// surfaces as an ESCALATION (never silently dropped). Returns `(run, project, bead)`.
    pub fn orphaned_reviewer_verdicts(&self) -> Result<Vec<(RunId, ProjectId, EntityRef)>> {
        let mut stmt = self.conn.prepare(
            "SELECT rb.run, rb.project_id, rb.entity_id
             FROM run_binding rb
             JOIN bead b ON b.id = rb.entity_id
             WHERE rb.role = 'Reviewer'
               AND rb.entity_kind = 'Bead'
               AND rb.verdict_produced = 1
               AND b.status = 'Reviewing'
               AND NOT EXISTS (SELECT 1 FROM merge_intent mi WHERE mi.bead_id = b.id)
               AND NOT EXISTS (SELECT 1 FROM withheld_gate wg
                               WHERE wg.on_kind = 'Bead' AND wg.on_id = b.id)
               AND NOT EXISTS (SELECT 1 FROM condition c
                               WHERE c.on_kind = 'Bead' AND c.on_id = b.id
                                 AND c.kind = 'Escalation' AND c.state = 'open')",
        )?;
        let rows: Vec<(String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(rows
            .into_iter()
            .map(|(run, project, bead)| {
                (
                    RunId::new(run),
                    ProjectId::new(project),
                    EntityRef::Bead(orc_protocol::domain::BeadId::new(bead)),
                )
            })
            .collect())
    }

    /// Whether a goal reviewer bound to `round` has produced its verdict (the durable witness of the
    /// composed gate's verdict half — see [`Db::hydrate_orchestration`]).
    fn goal_verdict_claimed_at_round(&self, goal: &str, round: u32) -> Result<bool> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM run_binding
             WHERE role = 'Reviewer' AND entity_kind = 'Goal' AND entity_id = ?1
               AND bound_round = ?2 AND verdict_produced = 1",
            rusqlite::params![goal, round as i64],
            |r| r.get(0),
        )?;
        Ok(n > 0)
    }

    /// Whether GOAL_COMPLETE was emitted for a goal (any state — it fires exactly once on delivery).
    fn goal_complete_emitted(&self, goal: &str) -> Result<bool> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM condition
             WHERE on_kind = 'Goal' AND on_id = ?1 AND kind = 'GoalComplete'",
            [goal],
            |r| r.get(0),
        )?;
        Ok(n > 0)
    }

    /// How many of a run's ordered transcript markers the supervisor has already folded (the durable
    /// consumption cursor; `0` before any). A restart resumes from here so a transcript re-read folds
    /// nothing twice.
    pub fn signal_cursor(&self, run: &RunId) -> Result<usize> {
        let n: Option<i64> = self
            .conn
            .query_row(
                "SELECT consumed FROM run_signal_cursor WHERE run = ?1",
                [run.as_str()],
                |r| r.get(0),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })?;
        Ok(n.unwrap_or(0) as usize)
    }

    /// Advance a run's durable signal-consumption cursor (monotonic; persisted after each fold).
    pub fn set_signal_cursor(&self, run: &RunId, consumed: usize) -> Result<()> {
        self.conn.execute(
            "INSERT INTO run_signal_cursor (run, consumed) VALUES (?1, ?2)
             ON CONFLICT(run) DO UPDATE SET consumed = excluded.consumed",
            rusqlite::params![run.as_str(), consumed as i64],
        )?;
        Ok(())
    }

    /// The captain run bound to a goal (the delivery recipient), from its durable binding.
    fn captain_run_for_goal(&self, goal: &str) -> Result<Option<RunId>> {
        let run: Option<String> = self
            .conn
            .query_row(
                "SELECT run FROM run_binding
                 WHERE role = 'Captain' AND entity_kind = 'Goal' AND entity_id = ?1
                 ORDER BY rowid DESC LIMIT 1",
                [goal],
                |r| r.get(0),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })?;
        Ok(run.map(RunId::new))
    }
}
