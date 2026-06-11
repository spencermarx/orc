//! Integration tests for the Phase-2 state engine over **real SQLite** (temp/in-memory dbs, an
//! injected fixed clock — no sleeps): the transactional command seam (§2), the condition lifecycle +
//! Inbox projection + mechanical mappings (§3), work-tracking (§5), and rebuild == incremental (§6).

use orc_protocol::domain::{
    AgentRole, AutoResolveTrigger, AutonomyPosture, AwaitingKind, BeadId, ConditionKind,
    DomainStatusKind, EntityCommand, EntityRef, EventKind, GoalId, Harness, IdempotencyKey,
    LifecyclePhase, ProjectId, RunId, WorkspaceId,
};
use orc_protocol::wire::{CommandOutcome, Topic};
use orc_store::{Db, FixedClock, WorkTracking, SYSTEM_WORKSPACE_ID};

fn db() -> Db {
    Db::open_in_memory_with_clock(Box::new(FixedClock::at(1_000))).unwrap()
}

fn key(s: &str) -> IdempotencyKey {
    IdempotencyKey::new(s)
}

fn create_project(db: &mut Db, k: &str) -> ProjectId {
    let r = db
        .apply_command(
            &key(k),
            &EntityCommand::CreateProject {
                workspace: WorkspaceId::new(SYSTEM_WORKSPACE_ID),
                name: "proj".into(),
                autonomy: AutonomyPosture::Interactive,
            },
        )
        .unwrap();
    assert_eq!(r.outcome, CommandOutcome::Applied);
    match &r.deltas[0].event {
        EventKind::ProjectCreated { project, .. } => project.clone(),
        other => panic!("expected ProjectCreated, got {other:?}"),
    }
}

fn create_goal(db: &mut Db, k: &str, project: &ProjectId) -> GoalId {
    let r = db
        .apply_command(
            &key(k),
            &EntityCommand::CreateGoal {
                project: project.clone(),
                name: "g".into(),
                branch: "goal/g".into(),
                phase: LifecyclePhase::Build,
            },
        )
        .unwrap();
    match &r.deltas[0].event {
        EventKind::GoalCreated { goal, .. } => goal.clone(),
        other => panic!("expected GoalCreated, got {other:?}"),
    }
}

fn create_bead(db: &mut Db, k: &str, project: &ProjectId, goal: &GoalId) -> BeadId {
    let r = db
        .apply_command(
            &key(k),
            &EntityCommand::CreateBead {
                project: project.clone(),
                goal: goal.clone(),
                title: "b".into(),
            },
        )
        .unwrap();
    match &r.deltas[0].event {
        EventKind::BeadCreated { bead, .. } => bead.clone(),
        other => panic!("expected BeadCreated, got {other:?}"),
    }
}

// ── §2 command seam ────────────────────────────────────────────────────────────────────────────────

#[test]
fn creating_an_entity_writes_a_row_and_an_event_in_one_transaction() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    // The write-model row exists…
    let goals = db.goals(&project).unwrap();
    assert_eq!(goals.len(), 1);
    assert_eq!(goals[0].id, goal);
    // …and the corresponding event was appended to the activity log in the same project's stream.
    let log = db.read_since(project.as_str(), "fleet", 0).unwrap();
    assert!(log
        .iter()
        .any(|(_, e)| matches!(e, EventKind::GoalCreated { .. })));
}

#[test]
fn a_duplicate_command_after_restart_is_not_reapplied() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("orc.sqlite");
    {
        let mut db = Db::open(&path).unwrap();
        let r = db
            .apply_command(
                &key("once"),
                &EntityCommand::CreateProject {
                    workspace: WorkspaceId::new(SYSTEM_WORKSPACE_ID),
                    name: "p".into(),
                    autonomy: AutonomyPosture::Yolo,
                },
            )
            .unwrap();
        assert_eq!(r.outcome, CommandOutcome::Applied);
    }
    // Restart: the committed idempotency table recognizes the re-delivered key — no second project.
    let mut db = Db::open(&path).unwrap();
    let r = db
        .apply_command(
            &key("once"),
            &EntityCommand::CreateProject {
                workspace: WorkspaceId::new(SYSTEM_WORKSPACE_ID),
                name: "p".into(),
                autonomy: AutonomyPosture::Yolo,
            },
        )
        .unwrap();
    assert_eq!(r.outcome, CommandOutcome::Duplicate);
    assert!(r.deltas.is_empty(), "a duplicate has no effect");
    // Exactly the system project + the one created (no duplicate row).
    assert_eq!(db.projects().unwrap().len(), 2);
}

#[test]
fn a_run_is_bound_to_its_entity_at_spawn_and_resolvable() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    let bead = create_bead(&mut db, "k3", &project, &goal);
    let run = RunId::new("run-1");
    db.apply_spawn(
        &key("spawn"),
        &run,
        &EntityRef::Bead(bead.clone()),
        AgentRole::Engineer,
        Harness::Fake,
        false,
    )
    .unwrap();
    // A later run-scoped fact resolves the RunId → the bead EntityRef via the binding.
    assert_eq!(db.run_entity(&run).unwrap(), Some(EntityRef::Bead(bead)));
    assert_eq!(db.run_project(&run).unwrap(), project);
}

// ── §3 condition lifecycle + Inbox ───────────────────────────────────────────────────────────────────

#[test]
fn an_emitted_condition_is_persisted_routed_and_counts_toward_needs_you() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    let bead = create_bead(&mut db, "k3", &project, &goal);
    db.apply_command(
        &key("emit"),
        &EntityCommand::EmitCondition {
            project: project.clone(),
            kind: ConditionKind::Question,
            on: EntityRef::Bead(bead),
            detail: Some("which db?".into()),
        },
    )
    .unwrap();
    let inbox = db.inbox(&project).unwrap();
    assert_eq!(inbox.len(), 1, "routed to the Inbox by its descriptor");
    assert_eq!(db.needs_you(&project).unwrap(), 1);
}

#[test]
fn a_trigger_resolves_only_the_matching_open_condition() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    let a = create_bead(&mut db, "k3", &project, &goal);
    let b = create_bead(&mut db, "k4", &project, &goal);
    for (k, bead) in [("ea", &a), ("eb", &b)] {
        db.apply_command(
            &key(k),
            &EntityCommand::EmitCondition {
                project: project.clone(),
                kind: ConditionKind::Question,
                on: EntityRef::Bead(bead.clone()),
                detail: None,
            },
        )
        .unwrap();
    }
    assert_eq!(db.inbox(&project).unwrap().len(), 2);
    // Resolve keyed to bead A only.
    db.apply_command(
        &key("res-a"),
        &EntityCommand::ResolveCondition {
            project: project.clone(),
            trigger: AutoResolveTrigger::AnswerProvided,
            on: EntityRef::Bead(a.clone()),
        },
    )
    .unwrap();
    let inbox = db.inbox(&project).unwrap();
    assert_eq!(inbox.len(), 1, "B's condition stays open");
    assert_eq!(inbox[0].condition.on, EntityRef::Bead(b));
}

#[test]
fn re_delivering_a_trigger_is_a_noop_and_inbox_auto_clears() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    let bead = create_bead(&mut db, "k3", &project, &goal);
    db.apply_command(
        &key("emit"),
        &EntityCommand::EmitCondition {
            project: project.clone(),
            kind: ConditionKind::Question,
            on: EntityRef::Bead(bead.clone()),
            detail: None,
        },
    )
    .unwrap();
    // First resolve clears the Inbox synchronously.
    let r1 = db
        .apply_command(
            &key("res1"),
            &EntityCommand::ResolveCondition {
                project: project.clone(),
                trigger: AutoResolveTrigger::AnswerProvided,
                on: EntityRef::Bead(bead.clone()),
            },
        )
        .unwrap();
    assert_eq!(r1.deltas.len(), 1, "one RESOLVED log entry");
    assert!(db.inbox(&project).unwrap().is_empty());
    assert_eq!(db.needs_you(&project).unwrap(), 0);
    // Re-delivering the trigger (a different key) resolves nothing — a true no-op.
    let r2 = db
        .apply_command(
            &key("res2"),
            &EntityCommand::ResolveCondition {
                project: project.clone(),
                trigger: AutoResolveTrigger::AnswerProvided,
                on: EntityRef::Bead(bead),
            },
        )
        .unwrap();
    assert!(
        r2.deltas.is_empty(),
        "nothing changes on a re-delivered trigger"
    );
}

#[test]
fn repeated_awaiting_facts_yield_one_question_that_clears_on_resume() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    let bead = create_bead(&mut db, "k3", &project, &goal);
    let run = RunId::new("run-1");
    db.apply_spawn(
        &key("spawn"),
        &run,
        &EntityRef::Bead(bead.clone()),
        AgentRole::Engineer,
        Harness::Fake,
        false,
    )
    .unwrap();
    // The supervisor reports AwaitingInput{Question} repeatedly — exactly one open QUESTION results.
    for _ in 0..3 {
        db.record_engine_event(
            &project,
            &Topic::Fleet,
            &EventKind::AgentAwaitingInput {
                run: run.clone(),
                kind: AwaitingKind::Question,
            },
        )
        .unwrap();
    }
    let inbox = db.inbox(&project).unwrap();
    assert_eq!(inbox.len(), 1, "emit-once: no duplicate QUESTION");
    assert_eq!(inbox[0].condition.kind, ConditionKind::Question);
    // Resuming work (out of Awaiting) auto-resolves it.
    db.record_engine_event(
        &project,
        &Topic::Fleet,
        &EventKind::AgentRunStateChanged {
            run: run.clone(),
            run_state: orc_protocol::domain::RunState::Working,
        },
    )
    .unwrap();
    assert!(db.inbox(&project).unwrap().is_empty(), "cleared on resume");
}

#[test]
fn permission_awaits_emit_no_condition() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    let bead = create_bead(&mut db, "k3", &project, &goal);
    let run = RunId::new("run-1");
    db.apply_spawn(
        &key("spawn"),
        &run,
        &EntityRef::Bead(bead),
        AgentRole::Engineer,
        Harness::Fake,
        false,
    )
    .unwrap();
    db.record_engine_event(
        &project,
        &Topic::Fleet,
        &EventKind::AgentAwaitingInput {
            run,
            kind: AwaitingKind::Permission,
        },
    )
    .unwrap();
    assert!(
        db.inbox(&project).unwrap().is_empty(),
        "Permission is answered by the write path — no QUESTION"
    );
}

#[test]
fn hitting_the_worker_cap_emits_a_capacity_condition() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    let bead = create_bead(&mut db, "k3", &project, &goal);
    let r = db
        .apply_spawn(
            &key("spawn"),
            &RunId::new("run-1"),
            &EntityRef::Bead(bead),
            AgentRole::Engineer,
            Harness::Fake,
            true, // over the worker cap
        )
        .unwrap();
    assert!(r.deltas.iter().any(|d| matches!(
        &d.event,
        EventKind::ConditionEmitted {
            kind: ConditionKind::Capacity,
            ..
        }
    )));
    // Capacity is ambient/FYI — not in the Inbox, not counted toward "Needs you".
    assert!(db.inbox(&project).unwrap().is_empty());
    assert_eq!(db.needs_you(&project).unwrap(), 0);
}

// ── §5 work-tracking ───────────────────────────────────────────────────────────────────────────────

#[test]
fn a_cycle_introducing_dependency_is_rejected() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    let a = create_bead(&mut db, "k3", &project, &goal);
    let b = create_bead(&mut db, "k4", &project, &goal);
    // A → B is fine.
    let ok = db
        .apply_command(
            &key("dep1"),
            &EntityCommand::AddBeadDependency {
                project: project.clone(),
                bead: a.clone(),
                depends_on: b.clone(),
            },
        )
        .unwrap();
    assert_eq!(ok.outcome, CommandOutcome::Applied);
    // B → A would close a cycle → rejected at write time.
    let bad = db
        .apply_command(
            &key("dep2"),
            &EntityCommand::AddBeadDependency {
                project: project.clone(),
                bead: b.clone(),
                depends_on: a.clone(),
            },
        )
        .unwrap();
    assert!(matches!(bad.outcome, CommandOutcome::Rejected { .. }));
    assert!(!db.would_cycle(&project, &a, &b).unwrap());
}

#[test]
fn ready_returns_only_unblocked_unassigned_beads() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    let a = create_bead(&mut db, "k3", &project, &goal);
    let b = create_bead(&mut db, "k4", &project, &goal);
    db.apply_command(
        &key("dep"),
        &EntityCommand::AddBeadDependency {
            project: project.clone(),
            bead: b.clone(),
            depends_on: a.clone(),
        },
    )
    .unwrap();
    // While A is not done, B is blocked; A itself is ready (unassigned, no deps).
    let ready: Vec<BeadId> = db
        .ready(&project)
        .unwrap()
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert!(ready.contains(&a));
    assert!(!ready.contains(&b), "B blocked on A");
    // A done = status Done AND merge recorded.
    db.apply_command(
        &key("done"),
        &EntityCommand::SetBeadStatus {
            project: project.clone(),
            bead: a.clone(),
            status: DomainStatusKind::Done,
        },
    )
    .unwrap();
    assert!(
        !db.ready(&project).unwrap().iter().any(|r| r.id == b),
        "status Done alone is not 'done' — the merge must be recorded too"
    );
    db.record_bead_merged(&a, "deadbeef").unwrap();
    assert!(
        db.ready(&project).unwrap().iter().any(|r| r.id == b),
        "now B is ready"
    );
    // Assigning B removes it from ready.
    db.apply_command(
        &key("assign"),
        &EntityCommand::AssignBead {
            project: project.clone(),
            bead: b.clone(),
            run: Some(RunId::new("r9")),
        },
    )
    .unwrap();
    assert!(!db.ready(&project).unwrap().iter().any(|r| r.id == b));
}

#[test]
fn the_review_round_counter_is_authoritative_and_survives_rebuild() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    let bead = create_bead(&mut db, "k3", &project, &goal);
    // Each transition into Reviewing bumps the authoritative round; Building between rounds resets the
    // "was reviewing" guard so the next Reviewing is a fresh round.
    for round in ["1", "2"] {
        db.apply_command(
            &key(&format!("rev{round}")),
            &EntityCommand::SetBeadStatus {
                project: project.clone(),
                bead: bead.clone(),
                status: DomainStatusKind::Reviewing,
            },
        )
        .unwrap();
        db.apply_command(
            &key(&format!("build{round}")),
            &EntityCommand::SetBeadStatus {
                project: project.clone(),
                bead: bead.clone(),
                status: DomainStatusKind::Building,
            },
        )
        .unwrap();
    }
    assert_eq!(db.review_round(&bead).unwrap(), Some(2));
    // Rebuilding projections must not change the authoritative count.
    db.rebuild_inbox().unwrap();
    assert_eq!(db.review_round(&bead).unwrap(), Some(2));
}

// ── §6 rebuild == incremental ─────────────────────────────────────────────────────────────────────

#[test]
fn inbox_rebuild_equals_incremental() {
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let goal = create_goal(&mut db, "k2", &project);
    let a = create_bead(&mut db, "k3", &project, &goal);
    let b = create_bead(&mut db, "k4", &project, &goal);
    // Emit two, resolve one — the live (incremental) Inbox.
    db.apply_command(
        &key("ea"),
        &EntityCommand::EmitCondition {
            project: project.clone(),
            kind: ConditionKind::Question,
            on: EntityRef::Bead(a.clone()),
            detail: None,
        },
    )
    .unwrap();
    db.apply_command(
        &key("eb"),
        &EntityCommand::EmitCondition {
            project: project.clone(),
            kind: ConditionKind::Blocked,
            on: EntityRef::Bead(b.clone()),
            detail: None,
        },
    )
    .unwrap();
    db.apply_command(
        &key("ra"),
        &EntityCommand::ResolveCondition {
            project: project.clone(),
            trigger: AutoResolveTrigger::AnswerProvided,
            on: EntityRef::Bead(a),
        },
    )
    .unwrap();
    let incremental = db.inbox(&project).unwrap();
    // A full rebuild from the activity log (total order) must equal the incremental fold.
    db.rebuild_inbox().unwrap();
    let rebuilt = db.inbox(&project).unwrap();
    assert_eq!(incremental, rebuilt);
    assert_eq!(rebuilt.len(), 1, "only B's Blocked remains open");
    assert_eq!(rebuilt[0].condition.kind, ConditionKind::Blocked);
}
