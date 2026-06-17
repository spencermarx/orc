//! UI read-projection **cold queries** (`add-ui-read-projections`) — the Roster, the dependency DAG,
//! the Inbox/Goal History tabs, and the goal-outcome record. Deterministic reads over the durable
//! write model + activity log; the only new durable state is the v8 `goal_outcome` record (written in
//! the delivery/abandon transaction). The live-state fields a cold query can't own (a roster member's
//! `run_state`) are filled by the caller from the live fleet.

use rusqlite::params;

use orc_protocol::domain::BeadId;
use orc_protocol::domain::{
    AgentRole, Condition, ConditionCause, ConditionHistoryEntry, ConditionId, ConditionKind,
    CorrelationId, CostFigure, DependencyEdge, EntityRef, EventKind, GoalHistoryEntry, GoalId,
    GoalResult, Harness, ProjectId, RunId,
};
use orc_protocol::wire::{ActivityRow, Seq, Topic};

use crate::enc::{dec, entity_from_parts};
use crate::{Db, Result};

impl Db {
    /// The goal's roster bindings — runs bound to the goal **or** to a bead under it, each carrying its
    /// role, inhabited entity, and **harness identity** (the run's CLI). The caller fills `run_state`
    /// from the live fleet (a cold query can't own liveness). Bindings with no recorded role/harness
    /// (a pre-v6/pre-v8 binding whose spawn event is absent) are skipped — not well-formed roster rows.
    #[allow(clippy::type_complexity)]
    pub fn goal_run_bindings(
        &self,
        goal: &GoalId,
    ) -> Result<Vec<(RunId, AgentRole, EntityRef, Harness)>> {
        let mut stmt = self.conn.prepare(
            "SELECT run, role, entity_kind, entity_id, harness FROM run_binding
             WHERE (entity_kind = 'Goal' AND entity_id = ?1)
                OR (entity_kind = 'Bead' AND entity_id IN (SELECT id FROM bead WHERE goal_id = ?1))
             ORDER BY rowid",
        )?;
        let rows: Vec<(String, Option<String>, String, String, Option<String>)> = stmt
            .query_map([goal.as_str()], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<std::result::Result<_, _>>()?;
        let mut out = Vec::new();
        for (run, role, ek, eid, harness) in rows {
            let (Some(role), Some(harness)) = (role, harness) else {
                continue;
            };
            out.push((
                RunId::new(run),
                dec::<AgentRole>(&role)?,
                entity_from_parts(&ek, &eid)?,
                dec::<Harness>(&harness)?,
            ));
        }
        Ok(out)
    }

    /// A bounded most-recent tail of the project's War-Log (BF-3) — the last `limit` **`Fleet`**-topic
    /// rows of the `activity_log`, returned **oldest→newest** for fold order. Each row carries its
    /// per-`(project, Fleet)` **`seq`** (the same cursor the live `Delta`/`read_since` carry — *not*
    /// the internal `log_seq`) and its decoded `event` + `caused_by` provenance, so a gateway folds
    /// the cold seed through the same War-Log reducer as the live stream and dedups the overlap by
    /// `(topic, seq)`. `AgentStream` bytes are ephemeral and never in the log, so the `Fleet` filter is
    /// the whole War-Log.
    pub fn recent_activity(&self, project: &ProjectId, limit: u32) -> Result<Vec<ActivityRow>> {
        // Take the most-recent `limit` by seq DESC, then reverse to oldest→newest for the reducer.
        let mut stmt = self.conn.prepare(
            "SELECT seq, event, caused_by FROM activity_log
             WHERE project_id = ?1 AND topic = 'fleet'
             ORDER BY seq DESC LIMIT ?2",
        )?;
        let rows: Vec<(i64, String, Option<String>)> = stmt
            .query_map(params![project.as_str(), limit], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<std::result::Result<_, _>>()?;
        let mut out = Vec::with_capacity(rows.len());
        for (seq, json, caused_by) in rows.into_iter().rev() {
            out.push(ActivityRow {
                topic: Topic::Fleet,
                seq: Seq(seq as u32),
                event: serde_json::from_str::<EventKind>(&json)?,
                caused_by: caused_by.map(CorrelationId::new),
            });
        }
        Ok(out)
    }

    /// The goal's bead-dependency DAG edges (`bead → depends_on`) over the beads under the goal.
    pub fn dependencies(&self, goal: &GoalId) -> Result<Vec<DependencyEdge>> {
        let mut stmt = self.conn.prepare(
            "SELECT bd.bead_id, bd.depends_on FROM bead_dependency bd
             JOIN bead b ON b.id = bd.bead_id
             WHERE b.goal_id = ?1 ORDER BY bd.bead_id, bd.depends_on",
        )?;
        let rows: Vec<(String, String)> = stmt
            .query_map([goal.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(rows
            .into_iter()
            .map(|(b, d)| DependencyEdge {
                bead: BeadId::new(b),
                depends_on: BeadId::new(d),
            })
            .collect())
    }

    /// A project's **resolved** conditions (the Inbox History tab) — the audit of what was raised and
    /// cleared, with each condition's typed `cause`, newest-resolved first.
    pub fn condition_history(&self, project: &ProjectId) -> Result<Vec<ConditionHistoryEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, kind, on_kind, on_id, detail, cause FROM condition
             WHERE project_id = ?1 AND state = 'resolved' ORDER BY resolved_seq DESC",
        )?;
        #[allow(clippy::type_complexity)]
        let rows: Vec<(
            String,
            String,
            String,
            String,
            Option<String>,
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
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        rows.into_iter()
            .map(|(id, kind, ok, oid, detail, cause)| {
                let kind = dec::<ConditionKind>(&kind)?;
                let on = entity_from_parts(&ok, &oid)?;
                Ok(ConditionHistoryEntry {
                    needs_you: kind.needs_you(),
                    on: on.clone(),
                    condition: Condition {
                        id: ConditionId::new(id),
                        kind,
                        on,
                        detail,
                        cause: cause.map(|c| dec::<ConditionCause>(&c)).transpose()?,
                    },
                })
            })
            .collect()
    }

    /// Persist a goal's completion outcome — the result, merged flag, PR/merge id, the **point-in-time
    /// `final_cost` snapshot** (the goal's runs may later be reaped), and the completion timestamp.
    /// Called **in the delivery/abandon transaction** so `GoalHistory` and the goal completion never
    /// diverge. Idempotent on the goal (a re-completion replaces the snapshot).
    pub fn record_goal_outcome(
        &mut self,
        goal: &GoalId,
        project: &ProjectId,
        result: GoalResult,
        merged: bool,
        pr_id: Option<&str>,
        final_cost: &CostFigure,
    ) -> Result<()> {
        let at_ms = self.clock.now_ms();
        self.conn.execute(
            "INSERT OR REPLACE INTO goal_outcome
               (goal_id, project_id, result, merged, pr_id, final_cost, at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                goal.as_str(),
                project.as_str(),
                result.label(),
                merged as i64,
                pr_id,
                final_cost.cost_usd(),
                at_ms
            ],
        )?;
        Ok(())
    }

    /// A project's delivered/abandoned goals + their outcome (the §13 Goal History table), newest
    /// first. `final_cost` reports the stored snapshot (`Unavailable` when no dollar figure was
    /// recorded — never a fabricated `$0`).
    pub fn goal_history(&self, project: &ProjectId) -> Result<Vec<GoalHistoryEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT go.goal_id, g.name, go.result, go.merged, go.pr_id, go.final_cost, go.at_ms
             FROM goal_outcome go JOIN goal g ON g.id = go.goal_id
             WHERE go.project_id = ?1 ORDER BY go.at_ms DESC",
        )?;
        #[allow(clippy::type_complexity)]
        let rows: Vec<(
            String,
            String,
            String,
            i64,
            Option<String>,
            Option<f64>,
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
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        rows.into_iter()
            .map(|(id, name, result, merged, pr, cost, at)| {
                // The snapshot stored the dollar figure only; `Unavailable` when none was recorded.
                let final_cost = match cost {
                    Some(c) => CostFigure::Known {
                        cost_usd: c,
                        tokens: 0,
                    },
                    None => CostFigure::Unavailable,
                };
                Ok(GoalHistoryEntry {
                    goal: GoalId::new(id),
                    name,
                    result: dec::<GoalResult>(&result)?,
                    merged: merged != 0,
                    pr_id: pr,
                    final_cost,
                    at_ms: at,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Db, FixedClock, SYSTEM_PROJECT_ID};
    use orc_protocol::domain::{
        AgentRole, CorrelationId, CostFigure, DomainStatus, DomainStatusKind, EntityCommand,
        EntityRef, EventKind, GoalResult, Harness, IdempotencyKey, ProjectId, RunId, RunState,
    };
    use orc_protocol::wire::Topic;

    /// Seed a real in-memory DB with a project, one goal, two beads (b1 → dep → b2), a bound run with
    /// cost telemetry, and return the goal id (minted store-side). A real-collaborator fixture.
    fn seeded() -> (Db, ProjectId, orc_protocol::domain::GoalId) {
        let mut db = Db::open_in_memory_with_clock(Box::new(FixedClock::at(1000))).unwrap();
        let project = ProjectId::new(SYSTEM_PROJECT_ID);
        let k = |s: &str| IdempotencyKey::new(s);
        let goal = {
            let applied = db
                .apply_command(
                    &k("g"),
                    &EntityCommand::CreateGoal {
                        project: project.clone(),
                        name: "ship-it".into(),
                        branch: "orc/goal/g".into(),
                        phase: orc_protocol::domain::LifecyclePhase::Build,
                        involve: Default::default(),
                        planning_seed: None,
                    },
                )
                .unwrap();
            applied
                .deltas
                .iter()
                .find_map(|d| match &d.event {
                    orc_protocol::domain::EventKind::GoalCreated { goal, .. } => Some(goal.clone()),
                    _ => None,
                })
                .unwrap()
        };
        let mut bead = |key: &str, title: &str| {
            let applied = db
                .apply_command(
                    &k(key),
                    &EntityCommand::CreateBead {
                        project: project.clone(),
                        goal: goal.clone(),
                        title: title.into(),
                        description: String::new(),
                        acceptance_criteria: String::new(),
                    },
                )
                .unwrap();
            applied
                .deltas
                .iter()
                .find_map(|d| match &d.event {
                    orc_protocol::domain::EventKind::BeadCreated { bead, .. } => Some(bead.clone()),
                    _ => None,
                })
                .unwrap()
        };
        let b1 = bead("b1", "first");
        let b2 = bead("b2", "second");
        db.apply_command(
            &k("dep"),
            &EntityCommand::AddBeadDependency {
                project: project.clone(),
                bead: b2.clone(),
                depends_on: b1.clone(),
            },
        )
        .unwrap();
        // A live engineer run on b1 with cost telemetry (Known) → the cost rollups + the roster.
        let run = orc_protocol::domain::RunId::new("r-eng");
        db.apply_spawn(
            &k("spawn"),
            &run,
            &EntityRef::Bead(b1.clone()),
            AgentRole::Engineer,
            Harness::Claude,
        )
        .unwrap();
        db.insert_cost_turn(
            &run,
            0,
            &CostFigure::Known {
                cost_usd: 2.5,
                tokens: 250,
            },
        )
        .unwrap();
        (db, project, goal)
    }

    #[test]
    fn cost_rollup_is_honest_and_rolls_up_the_scope_chain() {
        let (db, project, goal) = seeded();
        // The bead with telemetry: Known spend.
        let beads = db.beads(&goal).unwrap();
        let b1 = beads.iter().find(|b| b.title == "first").unwrap();
        let bead_fig = db
            .cost_rollup_figure(&EntityRef::Bead(b1.id.clone()), None)
            .unwrap();
        assert_eq!(bead_fig.cost_usd(), Some(2.5), "bead-scope Known spend");
        // It rolls up to the goal and the project (the run is bound to b1, under the goal/project).
        assert_eq!(
            db.cost_rollup_figure(&EntityRef::Goal(goal.clone()), None)
                .unwrap()
                .cost_usd(),
            Some(2.5)
        );
        assert_eq!(
            db.cost_rollup_figure(&EntityRef::Project(project.clone()), None)
                .unwrap()
                .cost_usd(),
            Some(2.5)
        );
        // A bead with NO telemetry is honestly Unavailable — never a fabricated $0.
        let b2 = beads.iter().find(|b| b.title == "second").unwrap();
        assert!(matches!(
            db.cost_rollup_figure(&EntityRef::Bead(b2.id.clone()), None)
                .unwrap(),
            CostFigure::Unavailable
        ));
    }

    #[test]
    fn beads_project_round_bearing_status_created_at_and_merge_state() {
        let (mut db, project, goal) = seeded();
        let b1 = db
            .beads(&goal)
            .unwrap()
            .into_iter()
            .find(|b| b.title == "first")
            .unwrap()
            .id;
        // created_at is the creation-instant clock value (FixedClock at 1000).
        let view = db
            .beads(&goal)
            .unwrap()
            .into_iter()
            .find(|b| b.id == b1)
            .unwrap();
        assert_eq!(view.created_at, 1000);
        assert_eq!(view.status, DomainStatus::Pending);
        assert!(view.merge.is_none(), "no merge intent yet");
        // Enter Reviewing → the projected status carries the round (REVIEWING · R1).
        db.apply_command(
            &IdempotencyKey::new("rev"),
            &EntityCommand::SetBeadStatus {
                project,
                bead: b1.clone(),
                status: DomainStatusKind::Reviewing,
            },
        )
        .unwrap();
        let view = db
            .beads(&goal)
            .unwrap()
            .into_iter()
            .find(|b| b.id == b1)
            .unwrap();
        assert_eq!(view.status, DomainStatus::Reviewing { round: 1 });
    }

    #[test]
    fn roster_dependencies_and_goal_history_project() {
        let (mut db, project, goal) = seeded();
        // Roster: the bound engineer run carries its role + harness identity (G20).
        let roster = db.goal_run_bindings(&goal).unwrap();
        assert_eq!(roster.len(), 1);
        assert_eq!(roster[0].1, AgentRole::Engineer);
        assert_eq!(
            roster[0].3,
            Harness::Claude,
            "harness identity is queryable"
        );
        // Dependencies: the b2 → b1 edge.
        let edges = db.dependencies(&goal).unwrap();
        assert_eq!(edges.len(), 1);
        // Goal history: persist an outcome, then read it back with its final_cost snapshot.
        db.record_goal_outcome(
            &goal,
            &project,
            GoalResult::Delivered,
            true,
            Some("PR#7"),
            &CostFigure::Known {
                cost_usd: 2.5,
                tokens: 0,
            },
        )
        .unwrap();
        let history = db.goal_history(&project).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].result, GoalResult::Delivered);
        assert_eq!(history[0].pr_id.as_deref(), Some("PR#7"));
        assert_eq!(history[0].final_cost.cost_usd(), Some(2.5));
    }

    #[test]
    fn recent_activity_returns_a_bounded_fleet_tail_oldest_to_newest_with_live_seqs() {
        let mut db = Db::open_in_memory_with_clock(Box::new(FixedClock::at(1000))).unwrap();
        let project = ProjectId::new(SYSTEM_PROJECT_ID);
        let run = RunId::new("r1");
        // Append N Fleet events; one carries War-Log provenance (a correlation), one is on the
        // ephemeral AgentStream topic (which must be excluded — terminal bytes are never the War Log).
        db.set_correlation(Some(CorrelationId::new("corr-7")));
        let live = db
            .record_engine_event(
                &project,
                &Topic::Fleet,
                &EventKind::AgentRunStateChanged {
                    run: run.clone(),
                    run_state: RunState::Working,
                },
            )
            .unwrap();
        // The per-(project, Fleet) seq the live stream carries (the store's i64 → the wire `Seq`).
        let live_seq = orc_protocol::wire::Seq(live[0].seq as u32);
        db.set_correlation(None);
        for i in 0..3u32 {
            db.record_engine_event(
                &project,
                &Topic::Fleet,
                &EventKind::AgentRunStateChanged {
                    run: RunId::new(format!("r{i}")),
                    run_state: RunState::Idle,
                },
            )
            .unwrap();
        }
        // An AgentStream event on its ephemeral topic — must NOT appear in the War-Log tail.
        db.record_engine_event(
            &project,
            &Topic::AgentStream { run: run.clone() },
            &EventKind::AgentOutput {
                run: run.clone(),
                bytes: orc_protocol::domain::TerminalBytes::new("noise"),
            },
        )
        .unwrap();

        // The bounded tail: the last 2 Fleet rows, oldest→newest, Fleet-filtered.
        let rows = db.recent_activity(&project, 2).unwrap();
        assert_eq!(rows.len(), 2, "bounded to the requested limit");
        assert!(
            rows.iter().all(|r| matches!(r.topic, Topic::Fleet)),
            "Fleet-filtered (AgentStream excluded)"
        );
        // Ascending seq (oldest→newest) for fold order.
        assert!(rows[0].seq < rows[1].seq, "oldest→newest");

        // The full tail carries the **live-aligned** `seq` + preserved `caused_by`.
        let all = db.recent_activity(&project, 100).unwrap();
        assert_eq!(all.len(), 4, "all four Fleet rows (AgentStream excluded)");
        assert_eq!(
            all[0].seq, live_seq,
            "carries the live Delta/read_since seq"
        );
        assert_eq!(
            all[0].caused_by.as_ref().map(|c| c.as_str()),
            Some("corr-7"),
            "War-Log provenance preserved"
        );
        assert!(all[1].caused_by.is_none(), "uncorrelated rows carry None");
    }

    #[test]
    fn goals_project_created_at_round_involve_and_gate_state() {
        let (mut db, project, goal) = seeded();
        let v = db.goals(&project).unwrap();
        let gv = v.iter().find(|g| g.id == goal).unwrap();
        assert_eq!(gv.created_at, 1000, "created_at from the creation instant");
        assert_eq!(gv.review_round, 0);
        assert!(gv.withheld_gate.is_none(), "no gate withheld yet");
        // Withhold a Delivery gate on the goal (the authoritative `withheld_gate` record) → it
        // surfaces on the view.
        db.apply_command(
            &IdempotencyKey::new("gate"),
            &EntityCommand::WithholdGate {
                project: project.clone(),
                kind: orc_protocol::domain::GateKind::Delivery,
                on: EntityRef::Goal(goal.clone()),
            },
        )
        .unwrap();
        let gv = db
            .goals(&project)
            .unwrap()
            .into_iter()
            .find(|g| g.id == goal)
            .unwrap();
        assert_eq!(
            gv.withheld_gate,
            Some(orc_protocol::domain::GateKind::Delivery),
            "the withheld gate is projected on GoalView"
        );
    }

    #[test]
    fn a_commands_effects_share_one_caused_by_and_a_duplicate_keeps_the_id() {
        let mut db = Db::open_in_memory_with_clock(Box::new(FixedClock::at(1))).unwrap();
        let project = ProjectId::new(SYSTEM_PROJECT_ID);
        // Stamp a correlation (the imperative shell does this at the cascade root) → the command's
        // appends carry it; clearing it makes a later append carry NULL.
        db.set_correlation(Some(orc_protocol::domain::CorrelationId::new("corr-A")));
        let applied = db
            .apply_command(
                &IdempotencyKey::new("k1"),
                &EntityCommand::EmitCondition {
                    project: project.clone(),
                    kind: orc_protocol::domain::ConditionKind::Escalation,
                    on: EntityRef::Project(project.clone()),
                    detail: None,
                    cause: None,
                },
            )
            .unwrap();
        assert!(applied
            .deltas
            .iter()
            .all(|d| d.caused_by.as_ref().map(|c| c.as_str()) == Some("corr-A")));
        // A duplicate redelivery (same idempotency key) appends nothing and keeps the original id.
        let dup = db
            .apply_command(
                &IdempotencyKey::new("k1"),
                &EntityCommand::EmitCondition {
                    project: project.clone(),
                    kind: orc_protocol::domain::ConditionKind::Escalation,
                    on: EntityRef::Project(project.clone()),
                    detail: None,
                    cause: None,
                },
            )
            .unwrap();
        assert!(dup.deltas.is_empty(), "a Duplicate appends nothing");
        assert_eq!(dup.outcome, orc_protocol::wire::CommandOutcome::Duplicate);
        // The stored row carries the correlation in its sibling column (inert to the event JSON, so
        // rebuild-equals-incremental holds — the projections never read caused_by).
        let (event_json, caused_by): (String, Option<String>) = db
            .conn
            .query_row(
                "SELECT event, caused_by FROM activity_log
                 WHERE caused_by IS NOT NULL ORDER BY log_seq DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert!(
            !event_json.contains("corr-A"),
            "correlation is NOT in the event JSON"
        );
        assert_eq!(
            caused_by.as_deref(),
            Some("corr-A"),
            "it is the sibling activity_log column"
        );
        // Clearing the correlation → a later autonomous append carries NULL.
        db.set_correlation(None);
        db.append_event(
            project.as_str(),
            "fleet",
            &orc_protocol::domain::EventKind::AgentReaped {
                run: orc_protocol::domain::RunId::new("r-x"),
            },
        )
        .unwrap();
        let null_count: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM activity_log WHERE caused_by IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            null_count >= 1,
            "an autonomous append carries NULL provenance"
        );
    }
}
