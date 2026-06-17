//! The **transactional command seam** — the heart of Phase 2.
//!
//! Each command runs in **one SQLite transaction**: durable idempotency check/write → write-model
//! mutation → `activity_log` append (assigning the per-topic seq from the total order) → live-promise
//! projection update → commit. The caller broadcasts **only after commit**. The walking-skeleton
//! in-memory `TopicLog`/`IdempotencyRegistry` are gone (direct cutover): the durable `activity_log` is
//! the source of sequence + history, and idempotency is a committed table.
//!
//! Two entry points reach this module: entity-lifecycle wire commands ([`Db::apply_command`]) and the
//! engine/liveness path ([`Db::apply_spawn`], [`Db::record_engine_event`], [`Db::emit_condition`]),
//! whose **mechanical mappings** (liveness `AwaitingInput{Question|Unknown}` → emit-once `QUESTION`,
//! resume → resolve) live here, not in the pure engine.

use rusqlite::{params, Connection};

use orc_protocol::domain::{
    AgentRole, AutoResolveTrigger, AwaitingKind, ConditionCause, ConditionKind, CorrelationId,
    EntityCommand, EntityRef, EventKind, GateKind, Harness, IdempotencyKey, ProjectId, RunId,
    RunState,
};
use orc_protocol::wire::{CommandOutcome, Topic};

use crate::activity;
use crate::clock::Clock;
use crate::enc::{enc, entity_from_parts, entity_parts};
use crate::{condition, ids, model, projection, work, Db, Result, StoreError, SYSTEM_PROJECT_ID};

/// One appended event, with the wire topic + the per-topic 64-bit seq — a delta to broadcast **after**
/// commit. The wire `Seq` is `u32`; the boundary cast lives in `orc-api`. `project` names the
/// **sequence space** the seq belongs to (seqs are per-(project, topic)): the fan-out keys its
/// per-connection watermark on it so two projects' interleaved fleet deltas never suppress each
/// other.
#[derive(Debug, Clone, PartialEq)] // not Eq: EventKind carries CostFigure (f64)
pub struct AppendedEvent {
    pub project: ProjectId,
    pub topic: Topic,
    pub seq: i64,
    pub event: EventKind,
    /// War-Log provenance — the correlation of the command that rooted this event's cascade (echoed on
    /// the broadcast `Delta`); `None` for autonomous/liveness/agent-output appends.
    pub caused_by: Option<CorrelationId>,
}

/// The result of applying a command: its outcome + the deltas committed (to broadcast after commit).
#[derive(Debug, Clone, PartialEq)] // not Eq: AppendedEvent carries EventKind (f64 cost)
pub struct Applied {
    pub outcome: CommandOutcome,
    pub deltas: Vec<AppendedEvent>,
}

/// Map a stored outcome to what a re-delivery returns: an already-applied command replays as
/// `Duplicate` (the deployed contract); a recorded rejection replays as itself.
pub fn replay(stored: CommandOutcome) -> CommandOutcome {
    match stored {
        CommandOutcome::Applied => CommandOutcome::Duplicate,
        other => other,
    }
}

// ── Durable idempotency (a committed table; survives restart) ──────────────────────────────────────

fn idem_get(conn: &Connection, key: &IdempotencyKey) -> Result<Option<CommandOutcome>> {
    let json: Option<String> = conn
        .query_row(
            "SELECT command_outcome FROM idempotency WHERE idempotency_key = ?1",
            [key.as_str()],
            |r| r.get(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })?;
    match json {
        None => Ok(None),
        Some(j) => Ok(Some(serde_json::from_str(&j)?)),
    }
}

fn idem_put(
    conn: &Connection,
    clock: &dyn Clock,
    key: &IdempotencyKey,
    outcome: &CommandOutcome,
) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO idempotency (idempotency_key, command_outcome, applied_at)
         VALUES (?1, ?2, ?3)",
        params![
            key.as_str(),
            serde_json::to_string(outcome)?,
            clock.now_ms()
        ],
    )?;
    Ok(())
}

// ── Append + materialize helpers (always on the project's `fleet` topic) ────────────────────────────

const FLEET: &str = "fleet";

/// Lift a provenance correlation string into the typed [`CorrelationId`] stamped on an `AppendedEvent`.
fn corr(caused_by: Option<&str>) -> Option<CorrelationId> {
    caused_by.map(CorrelationId::new)
}

fn emit_plain(
    tx: &Connection,
    clock: &dyn Clock,
    project: &str,
    event: EventKind,
    caused_by: Option<&str>,
) -> Result<AppendedEvent> {
    // Materialize the write-model row first: `ProjectCreated` creates the very project the
    // `activity_log` row's `project_id` foreign-keys to, so the row must exist before the append. The
    // clock stamps a new bead/goal's `created_at` (the same instant the creation event is appended).
    model::apply_event(tx, &ProjectId::new(project), clock.now_ms(), &event)?;
    let a = activity::append_caused(tx, clock, project, FLEET, &event, caused_by)?;
    projection::apply_event(tx, project, a.log_seq, &event)?;
    Ok(AppendedEvent {
        project: ProjectId::new(project),
        topic: Topic::Fleet,
        seq: a.seq,
        event,
        caused_by: corr(caused_by),
    })
}

#[allow(clippy::too_many_arguments)] // a persistence helper mirroring the condition row's columns + provenance
fn do_emit_condition(
    tx: &Connection,
    clock: &dyn Clock,
    project: &str,
    kind: ConditionKind,
    on: &EntityRef,
    detail: Option<&str>,
    cause: Option<ConditionCause>,
    caused_by: Option<&str>,
) -> Result<AppendedEvent> {
    let cid = ids::mint_condition_id();
    let event = EventKind::ConditionEmitted {
        condition: cid.clone(),
        kind,
        on: on.clone(),
        detail: detail.map(str::to_owned),
        cause,
    };
    let a = activity::append_caused(tx, clock, project, FLEET, &event, caused_by)?;
    condition::emit(tx, project, &cid, kind, on, detail, cause, a.log_seq)?;
    projection::apply_event(tx, project, a.log_seq, &event)?;
    Ok(AppendedEvent {
        project: ProjectId::new(project),
        topic: Topic::Fleet,
        seq: a.seq,
        event,
        caused_by: corr(caused_by),
    })
}

fn do_resolve_condition(
    tx: &Connection,
    clock: &dyn Clock,
    project: &str,
    trigger: AutoResolveTrigger,
    on: &EntityRef,
    caused_by: Option<&str>,
) -> Result<Option<AppendedEvent>> {
    // Peek first: a no-op resolve appends no `RESOLVED` log entry ("re-delivering a trigger is a no-op").
    if condition::open_ids_for_key(tx, project, trigger, on)?.is_empty() {
        return Ok(None);
    }
    let event = EventKind::ConditionResolved {
        trigger,
        on: on.clone(),
    };
    let a = activity::append_caused(tx, clock, project, FLEET, &event, caused_by)?;
    condition::resolve_keyed(tx, project, trigger, on, a.log_seq)?;
    projection::apply_event(tx, project, a.log_seq, &event)?;
    Ok(Some(AppendedEvent {
        project: ProjectId::new(project),
        topic: Topic::Fleet,
        seq: a.seq,
        event,
        caused_by: corr(caused_by),
    }))
}

// ── Withheld gates (the durable analog of conditions — at most one per entity) ──────────────────────

/// Withhold a gate on an entity, persisting the authoritative record + appending `GateWithheld`.
/// **At most one withheld gate per entity** (the `withheld_gate` primary key): a withhold onto an
/// already-gated entity is a no-op (appends nothing) — the durable analog of the emit-once condition
/// guard.
fn do_withhold_gate(
    tx: &Connection,
    clock: &dyn Clock,
    project: &str,
    kind: GateKind,
    on: &EntityRef,
    caused_by: Option<&str>,
) -> Result<Option<AppendedEvent>> {
    let (on_kind, on_id) = entity_parts(on);
    let exists: i64 = tx.query_row(
        "SELECT COUNT(*) FROM withheld_gate WHERE project_id = ?1 AND on_kind = ?2 AND on_id = ?3",
        params![project, on_kind, on_id],
        |r| r.get(0),
    )?;
    if exists > 0 {
        return Ok(None);
    }
    let event = EventKind::GateWithheld {
        kind,
        on: on.clone(),
    };
    let a = activity::append_caused(tx, clock, project, FLEET, &event, caused_by)?;
    tx.execute(
        "INSERT INTO withheld_gate (project_id, gate_kind, on_kind, on_id, emitted_seq)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![project, enc(&kind)?, on_kind, on_id, a.log_seq],
    )?;
    Ok(Some(AppendedEvent {
        project: ProjectId::new(project),
        topic: Topic::Fleet,
        seq: a.seq,
        event,
        caused_by: corr(caused_by),
    }))
}

/// Release the withheld gate on an entity (the generic `Approve` release), deleting the authoritative
/// record + appending `GateReleased`. A release with nothing withheld is a no-op (appends nothing),
/// mirroring the keyed condition resolve.
fn do_release_gate(
    tx: &Connection,
    clock: &dyn Clock,
    project: &str,
    kind: GateKind,
    on: &EntityRef,
    caused_by: Option<&str>,
) -> Result<Option<AppendedEvent>> {
    let (on_kind, on_id) = entity_parts(on);
    let deleted = tx.execute(
        "DELETE FROM withheld_gate WHERE project_id = ?1 AND on_kind = ?2 AND on_id = ?3",
        params![project, on_kind, on_id],
    )?;
    if deleted == 0 {
        return Ok(None);
    }
    let event = EventKind::GateReleased {
        kind,
        on: on.clone(),
    };
    let a = activity::append_caused(tx, clock, project, FLEET, &event, caused_by)?;
    Ok(Some(AppendedEvent {
        project: ProjectId::new(project),
        topic: Topic::Fleet,
        seq: a.seq,
        event,
        caused_by: corr(caused_by),
    }))
}

// ── Run → entity binding (persisted atomically at spawn) ────────────────────────────────────────────

/// Persist the run→entity binding, recording the **role** (so the fleet reconcile can restore a live
/// run's in-flight posture across a restart) and the **round bound at spawn** for a review run
/// (`None` for every other run). The bound round is what the `Reviewed` producer later joins — never
/// the agent echoing a round, never recomputed.
fn bind_run_tx(
    tx: &Connection,
    run: &RunId,
    inhabits: &EntityRef,
    project: &str,
    role: AgentRole,
    harness: Harness,
    bound_round: Option<u32>,
) -> Result<()> {
    let (kind, id) = entity_parts(inhabits);
    tx.execute(
        "INSERT INTO run_binding (run, project_id, entity_kind, entity_id, role, harness, bound_round)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(run) DO UPDATE SET project_id = excluded.project_id,
                                        entity_kind = excluded.entity_kind,
                                        entity_id = excluded.entity_id,
                                        role = excluded.role,
                                        harness = excluded.harness,
                                        bound_round = excluded.bound_round",
        params![
            run.as_str(),
            project,
            kind,
            id,
            enc(&role)?,
            enc(&harness)?,
            bound_round
        ],
    )?;
    Ok(())
}

fn run_entity_tx(conn: &Connection, run: &RunId) -> Result<Option<EntityRef>> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT entity_kind, entity_id FROM run_binding WHERE run = ?1",
            [run.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })?;
    match row {
        None => Ok(None),
        Some((k, id)) => Ok(Some(entity_from_parts(&k, &id)?)),
    }
}

// ── The lifecycle command builder (validate → mint → derive event → materialize) ────────────────────

/// Build + materialize the events for one entity-lifecycle command, within the transaction. Returns
/// the deltas, or `Err(StoreError::Rejected)` for a domain rejection (e.g. a dependency cycle) that
/// leaves the write model untouched. The agent-control family is **unrepresentable** here — the
/// command union is split by family, so this seam can only ever receive an [`EntityCommand`].
fn build(
    tx: &Connection,
    clock: &dyn Clock,
    kind: &EntityCommand,
    caused_by: Option<&str>,
) -> Result<Vec<AppendedEvent>> {
    match kind {
        EntityCommand::CreateProject {
            workspace,
            name,
            repo_path,
            worktree_root,
            default_branch,
        } => {
            let project = ids::mint_project_id();
            let ev = EventKind::ProjectCreated {
                project: project.clone(),
                workspace: workspace.clone(),
                name: name.clone(),
                repo_path: repo_path.clone(),
                worktree_root: worktree_root.clone(),
                // The seam resolves the documented default; the event carries the resolved value
                // (one home for the resolution — consumers never re-default).
                default_branch: default_branch.clone().unwrap_or_else(|| "main".to_owned()),
            };
            Ok(vec![emit_plain(
                tx,
                clock,
                project.as_str(),
                ev,
                caused_by,
            )?])
        }
        EntityCommand::CreateGoal {
            project,
            name,
            branch,
            phase,
            involve,
            planning_seed,
        } => {
            let goal = ids::mint_goal_id();
            let ev = EventKind::GoalCreated {
                goal,
                project: project.clone(),
                name: name.clone(),
                branch: branch.clone(),
                phase: *phase,
                involve: involve.clone(),
                // The board's planning input, distinct from `name` — persisted on the goal row by the
                // model apply, never derived from or overloaded onto the name.
                planning_seed: planning_seed.clone(),
            };
            Ok(vec![emit_plain(
                tx,
                clock,
                project.as_str(),
                ev,
                caused_by,
            )?])
        }
        EntityCommand::CreateBead {
            project,
            goal,
            title,
            description,
            acceptance_criteria,
        } => {
            let bead = ids::mint_bead_id();
            let ev = EventKind::BeadCreated {
                bead,
                goal: goal.clone(),
                project: project.clone(),
                title: title.clone(),
                description: description.clone(),
                acceptance_criteria: acceptance_criteria.clone(),
            };
            Ok(vec![emit_plain(
                tx,
                clock,
                project.as_str(),
                ev,
                caused_by,
            )?])
        }
        EntityCommand::SetGoalPhase {
            project,
            goal,
            phase,
        } => {
            let ev = EventKind::GoalPhaseSet {
                goal: goal.clone(),
                phase: *phase,
            };
            Ok(vec![emit_plain(
                tx,
                clock,
                project.as_str(),
                ev,
                caused_by,
            )?])
        }
        EntityCommand::AddBeadDependency {
            project,
            bead,
            depends_on,
        } => {
            if work::would_cycle(tx, project.as_str(), bead.as_str(), depends_on.as_str())? {
                return Err(StoreError::Rejected(format!(
                    "dependency {bead} → {depends_on} would introduce a cycle"
                )));
            }
            let ev = EventKind::BeadDependencyAdded {
                bead: bead.clone(),
                depends_on: depends_on.clone(),
            };
            Ok(vec![emit_plain(
                tx,
                clock,
                project.as_str(),
                ev,
                caused_by,
            )?])
        }
        EntityCommand::AssignBead { project, bead, run } => {
            let ev = EventKind::BeadAssigned {
                bead: bead.clone(),
                run: run.clone(),
            };
            Ok(vec![emit_plain(
                tx,
                clock,
                project.as_str(),
                ev,
                caused_by,
            )?])
        }
        EntityCommand::SetBeadStatus {
            project,
            bead,
            status,
        } => {
            // The `BeadStatusSet` event carries the **round-bearing** `DomainStatus` — the round rides
            // from the authoritative `bead_review` column (the command stays round-erased; the round is
            // engine/store-owned). One source of the increment rule (see [`model::status_with_round`]).
            let domain_status = model::status_with_round(tx, bead.as_str(), *status)?;
            let ev = EventKind::BeadStatusSet {
                bead: bead.clone(),
                status: domain_status,
            };
            Ok(vec![emit_plain(
                tx,
                clock,
                project.as_str(),
                ev,
                caused_by,
            )?])
        }
        EntityCommand::EmitCondition {
            project,
            kind,
            on,
            detail,
            cause,
        } => Ok(vec![do_emit_condition(
            tx,
            clock,
            project.as_str(),
            *kind,
            on,
            detail.as_deref(),
            *cause,
            caused_by,
        )?]),
        EntityCommand::ResolveCondition {
            project,
            trigger,
            on,
        } => Ok(
            do_resolve_condition(tx, clock, project.as_str(), *trigger, on, caused_by)?
                .into_iter()
                .collect(),
        ),
        EntityCommand::WithholdGate { project, kind, on } => {
            Ok(
                do_withhold_gate(tx, clock, project.as_str(), *kind, on, caused_by)?
                    .into_iter()
                    .collect(),
            )
        }
        EntityCommand::ReleaseGate { project, kind, on } => {
            Ok(
                do_release_gate(tx, clock, project.as_str(), *kind, on, caused_by)?
                    .into_iter()
                    .collect(),
            )
        }
    }
}

impl Db {
    /// The recorded outcome for an idempotency key, if already applied (the durable pre-check).
    pub fn idempotency_outcome(&self, key: &IdempotencyKey) -> Result<Option<CommandOutcome>> {
        idem_get(&self.conn, key)
    }

    /// Record a command's outcome under its idempotency key (for agent-control commands whose effects
    /// ran via the host outside a single store transaction). Idempotent.
    pub fn record_idempotency(
        &mut self,
        key: &IdempotencyKey,
        outcome: &CommandOutcome,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        idem_put(&tx, self.clock.as_ref(), key, outcome)?;
        tx.commit()?;
        Ok(())
    }

    /// Apply an **entity-lifecycle** command in one transaction (idempotency → write-model → activity
    /// append → live projection → commit). Returns the outcome + deltas to broadcast after commit.
    pub fn apply_command(&mut self, key: &IdempotencyKey, kind: &EntityCommand) -> Result<Applied> {
        // The current command's provenance correlation (stamped by the imperative shell at the cascade
        // root). A `Duplicate` is caught above (it appends nothing), so the original id is kept.
        let caused_by = self
            .current_correlation
            .as_ref()
            .map(|c| c.as_str().to_owned());
        let tx = self.conn.transaction()?;
        if let Some(prev) = idem_get(&tx, key)? {
            // A duplicate: nothing changes; replay the original disposition.
            return Ok(Applied {
                outcome: replay(prev),
                deltas: vec![],
            });
        }
        let (outcome, deltas) = match build(&tx, self.clock.as_ref(), kind, caused_by.as_deref()) {
            Ok(deltas) => (CommandOutcome::Applied, deltas),
            Err(StoreError::Rejected(reason)) => (CommandOutcome::Rejected { reason }, vec![]),
            Err(e) => return Err(e), // real error → tx drops → rollback
        };
        idem_put(&tx, self.clock.as_ref(), key, &outcome)?;
        tx.commit()?;
        Ok(Applied { outcome, deltas })
    }

    /// Persist the run→entity binding **and** append `AgentSpawned` in one transaction (decision (c):
    /// the binding lands atomically at spawn — no unbound window). Records idempotency. (The worker
    /// cap is enforced per project at dispatch — the fold's `ready` — not at spawn.)
    pub fn apply_spawn(
        &mut self,
        key: &IdempotencyKey,
        run: &RunId,
        inhabits: &EntityRef,
        role: AgentRole,
        harness: Harness,
    ) -> Result<Applied> {
        let tx = self.conn.transaction()?;
        if let Some(prev) = idem_get(&tx, key)? {
            return Ok(Applied {
                outcome: replay(prev),
                deltas: vec![],
            });
        }
        let project =
            model::project_of(&tx, inhabits)?.unwrap_or_else(|| SYSTEM_PROJECT_ID.to_owned());
        // A reviewer spawned onto a bead/goal is **bound to the round it judges** — read from the
        // authoritative `bead_review`/`goal_review` column in this same transaction (the
        // `SetBeadStatus → Reviewing` / `SetGoalPhase → Review` increment precedes the fold-emitted
        // reviewer `Launch` in command order). The goal-tier binding is what makes the goal reviewer's
        // verdict fold live (it was warn-dropped on a NULL bound round).
        let bound_round = match (role, inhabits) {
            (AgentRole::Reviewer, EntityRef::Bead(bead)) => {
                model::review_round(&tx, bead.as_str())?
            }
            (AgentRole::Reviewer, EntityRef::Goal(goal)) => {
                model::goal_review_round(&tx, goal.as_str())?
            }
            _ => None,
        };
        let caused_by = self
            .current_correlation
            .as_ref()
            .map(|c| c.as_str().to_owned());
        bind_run_tx(&tx, run, inhabits, &project, role, harness, bound_round)?;
        let deltas = vec![emit_plain(
            &tx,
            self.clock.as_ref(),
            &project,
            EventKind::AgentSpawned {
                run: run.clone(),
                role,
                harness,
            },
            caused_by.as_deref(),
        )?];
        idem_put(&tx, self.clock.as_ref(), key, &CommandOutcome::Applied)?;
        tx.commit()?;
        Ok(Applied {
            outcome: CommandOutcome::Applied,
            deltas,
        })
    }

    /// Durably append an engine-emitted event for a project (on `topic`) **and apply the mechanical
    /// mappings** in one transaction: `AgentAwaitingInput{Question|Unknown}` → emit-once `QUESTION` on
    /// the run's bound entity; a run-state change **out of** Awaiting → resolve that `QUESTION` and
    /// update the bead's authoritative liveness. Returns every delta to broadcast after commit.
    pub fn record_engine_event(
        &mut self,
        project: &ProjectId,
        topic: &Topic,
        event: &EventKind,
    ) -> Result<Vec<AppendedEvent>> {
        let caused_by = self
            .current_correlation
            .as_ref()
            .map(|c| c.as_str().to_owned());
        let tx = self.conn.transaction()?;
        let topic_key = activity::topic_key(topic);
        let a = activity::append_caused(
            &tx,
            self.clock.as_ref(),
            project.as_str(),
            &topic_key,
            event,
            caused_by.as_deref(),
        )?;
        model::apply_event(&tx, project, self.clock.now_ms(), event)?;
        projection::apply_event(&tx, project.as_str(), a.log_seq, event)?;
        let mut out = vec![AppendedEvent {
            project: project.clone(),
            topic: topic.clone(),
            seq: a.seq,
            event: event.clone(),
            caused_by: corr(caused_by.as_deref()),
        }];
        match event {
            // Emit-once QUESTION on entering Awaiting for a question (Unknown fails safe to a human).
            // Permission/Menu are answered by the write path and emit no condition. The mapping has
            // **no entity-kind guard** (BF-6): the inhabited entity may be a bead, a goal, or a
            // project — a bare fleet run resolving to `EntityRef::Project` surfaces a QUESTION on that
            // project just the same, so the zero-unanswered invariant holds for *every* run.
            EventKind::AgentAwaitingInput { run, detail }
                if matches!(
                    detail.kind(),
                    AwaitingKind::Question | AwaitingKind::Unknown
                ) =>
            {
                if let Some(entity) = run_entity_tx(&tx, run)? {
                    if !condition::open_exists(
                        &tx,
                        project.as_str(),
                        ConditionKind::Question,
                        &entity,
                    )? {
                        out.push(do_emit_condition(
                            &tx,
                            self.clock.as_ref(),
                            project.as_str(),
                            ConditionKind::Question,
                            &entity,
                            None,
                            None, // the mechanical liveness→QUESTION mapping carries no typed cause
                            caused_by.as_deref(),
                        )?);
                    }
                }
            }
            // Resuming work (any run-state other than Awaiting) clears the open QUESTION and refreshes
            // the bead's authoritative liveness column.
            EventKind::AgentRunStateChanged { run, run_state }
                if *run_state != RunState::Awaiting =>
            {
                if let Some(entity) = run_entity_tx(&tx, run)? {
                    if let EntityRef::Bead(b) = &entity {
                        model::set_bead_run_state(&tx, b.as_str(), *run_state)?;
                    }
                    if let Some(delta) = do_resolve_condition(
                        &tx,
                        self.clock.as_ref(),
                        project.as_str(),
                        AutoResolveTrigger::AnswerProvided,
                        &entity,
                        caused_by.as_deref(),
                    )? {
                        out.push(delta);
                    }
                }
            }
            _ => {}
        }
        tx.commit()?;
        Ok(out)
    }

    /// Emit a condition onto an entity (the general emission API + the `Capacity` mechanical mapping),
    /// in one transaction. Returns the delta(s) to broadcast after commit.
    pub fn emit_condition(
        &mut self,
        project: &ProjectId,
        kind: ConditionKind,
        on: &EntityRef,
        detail: Option<&str>,
    ) -> Result<Vec<AppendedEvent>> {
        let caused_by = self
            .current_correlation
            .as_ref()
            .map(|c| c.as_str().to_owned());
        let tx = self.conn.transaction()?;
        let d = do_emit_condition(
            &tx,
            self.clock.as_ref(),
            project.as_str(),
            kind,
            on,
            detail,
            None,
            caused_by.as_deref(),
        )?;
        tx.commit()?;
        Ok(vec![d])
    }

    /// The project a run is bound to (for scoping its activity), or the system project if unbound.
    pub fn run_project(&self, run: &RunId) -> Result<ProjectId> {
        let p: Option<String> = self
            .conn
            .query_row(
                "SELECT project_id FROM run_binding WHERE run = ?1",
                [run.as_str()],
                |r| r.get(0),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })?;
        Ok(ProjectId::new(
            p.unwrap_or_else(|| SYSTEM_PROJECT_ID.to_owned()),
        ))
    }

    /// The entity a run inhabits (resolving a run-scoped liveness fact to its bead/goal).
    pub fn run_entity(&self, run: &RunId) -> Result<Option<EntityRef>> {
        run_entity_tx(&self.conn, run)
    }

    /// The review round a run was **bound to at spawn** (`None` for a non-review run / unknown
    /// run). The `Reviewed` producer joins run → this record — never the agent echoing a round.
    pub fn bound_round(&self, run: &RunId) -> Result<Option<u32>> {
        let round: Option<Option<i64>> = self
            .conn
            .query_row(
                "SELECT bound_round FROM run_binding WHERE run = ?1",
                [run.as_str()],
                |r| r.get(0),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })?;
        Ok(round.flatten().map(|r| r as u32))
    }

    /// Claim the **one verdict per reviewer run**: atomically flips the run's `verdict_produced`
    /// flag and returns whether THIS caller won the claim. A transcript re-read (same daemon run or
    /// across a restart) finds the flag already set and produces nothing — idempotent by
    /// construction, durably.
    pub fn claim_reviewer_verdict(&mut self, run: &RunId) -> Result<bool> {
        let changed = self.conn.execute(
            "UPDATE run_binding SET verdict_produced = 1 WHERE run = ?1 AND verdict_produced = 0",
            [run.as_str()],
        )?;
        Ok(changed == 1)
    }

    /// The project an entity belongs to (scoping a wire-produced engine event like `Approve`).
    pub fn entity_project(&self, on: &EntityRef) -> Result<Option<ProjectId>> {
        Ok(model::project_of(&self.conn, on)?.map(ProjectId::new))
    }

    /// The live run inhabiting an entity — the recipient of a `ProvideAnswer` down-channel. A bead's
    /// **assignee** column is authoritative (an ephemeral reviewer/resolver also binds to the bead,
    /// but the engineer *works* it); any other entity resolves to its most recent run binding.
    pub fn entity_run(&self, on: &EntityRef) -> Result<Option<RunId>> {
        if let EntityRef::Bead(bead) = on {
            let assignee: Option<String> = self
                .conn
                .query_row(
                    "SELECT assignee FROM bead WHERE id = ?1",
                    [bead.as_str()],
                    |r| r.get(0),
                )
                .or_else(|e| match e {
                    rusqlite::Error::QueryReturnedNoRows => Ok(None),
                    other => Err(other),
                })?;
            if let Some(run) = assignee {
                return Ok(Some(RunId::new(run)));
            }
        }
        let (kind, id) = entity_parts(on);
        let run: Option<String> = self
            .conn
            .query_row(
                "SELECT run FROM run_binding WHERE entity_kind = ?1 AND entity_id = ?2
                 ORDER BY rowid DESC LIMIT 1",
                params![kind, id],
                |r| r.get(0),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })?;
        Ok(run.map(RunId::new))
    }

    /// The "Needs you" rollup (open needs-you conditions; read ≠ resolved).
    pub fn needs_you(&self, project: &ProjectId) -> Result<u32> {
        condition::needs_you_count(&self.conn, project.as_str())
    }

    /// Whether an open condition of `kind` exists on `on` — the **authoritative** open-condition check
    /// (the `condition` table), independent of the fold's in-memory read model (which only tracks
    /// projects it has materialized). The budget re-eval pass's `BudgetAlert` emit-once guard reads this.
    pub fn condition_open(
        &self,
        project: &ProjectId,
        kind: ConditionKind,
        on: &EntityRef,
    ) -> Result<bool> {
        condition::open_exists(&self.conn, project.as_str(), kind, on)
    }

    /// The live Inbox queue for a project (the served read model; rendering is Phase 4).
    pub fn inbox(&self, project: &ProjectId) -> Result<Vec<projection::InboxItem>> {
        projection::inbox(&self.conn, project.as_str())
    }

    /// The live Inbox as wire entries (the `Query` result; read ≠ resolved).
    pub fn inbox_entries(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<orc_protocol::domain::InboxEntry>> {
        Ok(self
            .inbox(project)?
            .into_iter()
            .map(|i| orc_protocol::domain::InboxEntry {
                on: i.condition.on.clone(),
                needs_you: i.needs_you,
                condition: i.condition,
            })
            .collect())
    }

    /// Every project (read-model snapshot).
    pub fn projects(&self) -> Result<Vec<orc_protocol::domain::ProjectView>> {
        model::projects(&self.conn)
    }

    /// A project's goals (read-model snapshot).
    pub fn goals(&self, project: &ProjectId) -> Result<Vec<orc_protocol::domain::GoalView>> {
        model::goals(&self.conn, project.as_str())
    }

    /// A goal's beads (read-model snapshot).
    pub fn beads(
        &self,
        goal: &orc_protocol::domain::GoalId,
    ) -> Result<Vec<orc_protocol::domain::BeadView>> {
        model::beads(&self.conn, goal.as_str())
    }

    /// The authoritative review-round counter for a bead (read from its column).
    pub fn review_round(&self, bead: &orc_protocol::domain::BeadId) -> Result<Option<u32>> {
        model::review_round(&self.conn, bead.as_str())
    }

    /// The authoritative goal-review-round counter for a goal (read from its column) — the goal-tier
    /// analog of [`Db::review_round`]; the `Reviewed` producer joins a goal reviewer's run → this.
    pub fn goal_review_round(&self, goal: &orc_protocol::domain::GoalId) -> Result<Option<u32>> {
        model::goal_review_round(&self.conn, goal.as_str())
    }

    /// Every withheld gate for a project, as `(kind, entity)` pairs — the durable record
    /// `add-restart-and-resume-continuity` rebuilds the in-flight gates from (and the M2 restart
    /// test asserts survives a reopen).
    pub fn withheld_gates(&self, project: &ProjectId) -> Result<Vec<(GateKind, EntityRef)>> {
        let mut stmt = self.conn.prepare(
            "SELECT gate_kind, on_kind, on_id FROM withheld_gate WHERE project_id = ?1
             ORDER BY emitted_seq",
        )?;
        let rows: Vec<(String, String, String)> = stmt
            .query_map([project.as_str()], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<std::result::Result<_, _>>()?;
        rows.into_iter()
            .map(|(kind, on_kind, on_id)| {
                Ok((
                    crate::enc::dec::<GateKind>(&kind)?,
                    entity_from_parts(&on_kind, &on_id)?,
                ))
            })
            .collect()
    }

    /// Record a bead's branch ff-merge (the second half of the "done" definition; called by git topology).
    pub fn record_bead_merged(
        &mut self,
        bead: &orc_protocol::domain::BeadId,
        sha: &str,
    ) -> Result<()> {
        work::record_bead_merged(&self.conn, bead.as_str(), sha)
    }
}
