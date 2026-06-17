//! Integration tests for the Phase-2 state engine over **real SQLite** (temp/in-memory dbs, an
//! injected fixed clock — no sleeps): the transactional command seam (§2), the condition lifecycle +
//! Inbox projection + mechanical mappings (§3), work-tracking (§5), and rebuild == incremental (§6).

use orc_protocol::domain::{
    AgentRole, AutoResolveTrigger, AwaitingDetail, BeadId, ConditionKind, DomainStatusKind,
    EntityCommand, EntityRef, EventKind, GoalId, Harness, IdempotencyKey, LifecyclePhase,
    ProjectId, RunId, WorkspaceId,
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
                repo_path: "/tmp/repo".into(),
                worktree_root: "/tmp/worktrees".into(),
                default_branch: None,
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
                involve: Default::default(),
                planning_seed: None,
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
                description: "build it".into(),
                acceptance_criteria: "it works".into(),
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
fn created_entities_carry_the_live_execution_fields_end_to_end() {
    let mut db = db();
    // CreateProject → ProjectCreated (resolved default branch) → typed 'real' row → view.
    let r = db
        .apply_command(
            &key("p-fields"),
            &EntityCommand::CreateProject {
                workspace: WorkspaceId::new(SYSTEM_WORKSPACE_ID),
                name: "fields".into(),
                repo_path: "/repos/fields".into(),
                worktree_root: "/repos/fields-wt".into(),
                default_branch: None, // → the documented 'main', resolved by the seam
            },
        )
        .unwrap();
    let project = match &r.deltas[0].event {
        EventKind::ProjectCreated {
            project,
            repo_path,
            worktree_root,
            default_branch,
            ..
        } => {
            assert_eq!(repo_path, "/repos/fields");
            assert_eq!(worktree_root, "/repos/fields-wt");
            assert_eq!(
                default_branch, "main",
                "the event carries the RESOLVED default"
            );
            project.clone()
        }
        other => panic!("expected ProjectCreated, got {other:?}"),
    };
    let view = db
        .projects()
        .unwrap()
        .into_iter()
        .find(|p| p.id == project)
        .unwrap();
    assert_eq!(view.kind, orc_protocol::domain::ProjectKind::Real);
    assert_eq!(view.repo_path.as_deref(), Some("/repos/fields"));
    assert_eq!(view.worktree_root.as_deref(), Some("/repos/fields-wt"));
    assert_eq!(view.default_branch, "main");
    // The git-location accessor keys off the typed discriminant; the system project yields None.
    let loc = db.project_git(&project).unwrap().expect("real has a repo");
    assert_eq!(loc.default_branch, "main");
    assert!(db
        .project_git(&ProjectId::new(orc_store::SYSTEM_PROJECT_ID))
        .unwrap()
        .is_none());

    // CreateGoal → GoalCreated carries the involve overrides (the gates' carrier).
    let involve = orc_protocol::domain::InvolveOverrides {
        plan: Some(orc_protocol::domain::InvolveChoice::Never),
        goal_review: None,
        delivery: Some(orc_protocol::domain::InvolveChoice::Always),
    };
    let r = db
        .apply_command(
            &key("g-fields"),
            &EntityCommand::CreateGoal {
                project: project.clone(),
                name: "g".into(),
                branch: "orc/goal/g".into(),
                phase: LifecyclePhase::Build,
                involve: involve.clone(),
                planning_seed: None,
            },
        )
        .unwrap();
    let goal = match &r.deltas[0].event {
        EventKind::GoalCreated {
            goal,
            involve: carried,
            ..
        } => {
            assert_eq!(carried, &involve);
            goal.clone()
        }
        other => panic!("expected GoalCreated, got {other:?}"),
    };
    assert_eq!(
        db.goal_branch(&goal).unwrap().as_deref(),
        Some("orc/goal/g")
    );

    // CreateBead → BeadCreated carries the detail → row → view (provision None until provisioned).
    let r = db
        .apply_command(
            &key("b-fields"),
            &EntityCommand::CreateBead {
                project: project.clone(),
                goal: goal.clone(),
                title: "wire it".into(),
                description: "wire the live path".into(),
                acceptance_criteria: "the engineer spawns".into(),
            },
        )
        .unwrap();
    let bead = match &r.deltas[0].event {
        EventKind::BeadCreated {
            bead,
            description,
            acceptance_criteria,
            ..
        } => {
            assert_eq!(description, "wire the live path");
            assert_eq!(acceptance_criteria, "the engineer spawns");
            bead.clone()
        }
        other => panic!("expected BeadCreated, got {other:?}"),
    };
    let view = db
        .beads(&goal)
        .unwrap()
        .into_iter()
        .find(|b| b.id == bead)
        .unwrap();
    assert_eq!(view.description, "wire the live path");
    assert_eq!(view.acceptance_criteria, "the engineer spawns");
    assert_eq!(view.provision, None, "NULL = not-yet-provisioned (typed)");
    assert_eq!(db.bead_provision(&bead).unwrap(), None);
}

#[test]
fn create_goal_persists_the_planning_seed_distinct_from_the_name() {
    // BF-2 regression lock: a multi-paragraph planning seed is preserved in full and kept distinct
    // from the short display name (the deleted `goal_name`-as-seed overload could never do both).
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let seed = "Critique this plan:\n\nPara one — the data model.\n\nPara two — the seam.";
    let r = db
        .apply_command(
            &key("g-seed"),
            &EntityCommand::CreateGoal {
                project: project.clone(),
                name: "fix-auth".into(),
                branch: "orc/goal/g".into(),
                phase: LifecyclePhase::Plan,
                involve: Default::default(),
                planning_seed: Some(seed.to_string()),
            },
        )
        .unwrap();
    // The GoalCreated event carries both, independently.
    let goal = match &r.deltas[0].event {
        EventKind::GoalCreated {
            goal,
            name,
            planning_seed,
            ..
        } => {
            assert_eq!(name, "fix-auth", "name stays a short label");
            assert_eq!(
                planning_seed.as_deref(),
                Some(seed),
                "the full multi-paragraph seed is carried (not truncated into the name)"
            );
            goal.clone()
        }
        other => panic!("expected GoalCreated, got {other:?}"),
    };
    // Persisted on the goal row → restored by hydration (the orchestration board's seed source).
    let hydrated = db.hydrate_orchestration().unwrap();
    let hg = hydrated.goals.iter().find(|g| g.id == goal).unwrap();
    assert_eq!(hg.name, "fix-auth");
    assert_eq!(hg.planning_seed.as_deref(), Some(seed));

    // An absent seed is the valid Draft (compose-from-scratch) state.
    let r2 = db
        .apply_command(
            &key("g-draft"),
            &EntityCommand::CreateGoal {
                project: project.clone(),
                name: "draft-goal".into(),
                branch: "orc/goal/g2".into(),
                phase: LifecyclePhase::Plan,
                involve: Default::default(),
                planning_seed: None,
            },
        )
        .unwrap();
    let draft = match &r2.deltas[0].event {
        EventKind::GoalCreated {
            goal,
            planning_seed,
            ..
        } => {
            assert_eq!(planning_seed.as_deref(), None, "None ⇒ Draft");
            goal.clone()
        }
        other => panic!("expected GoalCreated, got {other:?}"),
    };
    let hydrated = db.hydrate_orchestration().unwrap();
    let dg = hydrated.goals.iter().find(|g| g.id == draft).unwrap();
    assert_eq!(dg.planning_seed, None);
}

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
                    repo_path: "/tmp/repo".into(),
                    worktree_root: "/tmp/worktrees".into(),
                    default_branch: None,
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
                repo_path: "/tmp/repo".into(),
                worktree_root: "/tmp/worktrees".into(),
                default_branch: None,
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
            cause: None,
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
                cause: None,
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
            cause: None,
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
    )
    .unwrap();
    // The supervisor reports AwaitingInput{Question} repeatedly — exactly one open QUESTION results.
    for _ in 0..3 {
        db.record_engine_event(
            &project,
            &Topic::Fleet,
            &EventKind::AgentAwaitingInput {
                run: run.clone(),
                detail: AwaitingDetail::Question,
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
    )
    .unwrap();
    db.record_engine_event(
        &project,
        &Topic::Fleet,
        &EventKind::AgentAwaitingInput {
            run,
            detail: AwaitingDetail::Permission,
        },
    )
    .unwrap();
    assert!(
        db.inbox(&project).unwrap().is_empty(),
        "Permission is answered by the write path — no QUESTION"
    );
}

#[test]
fn a_bare_fleet_run_question_surfaces_on_its_project_and_clears() {
    // BF-6 lock: a **bare fleet run** (launched directly, inhabiting the system project — no
    // goal/bead) whose binding resolves to `EntityRef::Project` surfaces a QUESTION on that project,
    // so the zero-unanswered invariant holds for every run, orchestrated or not (no entity-kind guard).
    let mut db = db();
    let project = ProjectId::new(orc_store::SYSTEM_PROJECT_ID);
    let run = RunId::new("fleet-run");
    db.apply_spawn(
        &key("spawn"),
        &run,
        &EntityRef::Project(project.clone()),
        AgentRole::Engineer,
        Harness::Fake,
    )
    .unwrap();
    // A repeated Question await raises exactly one open QUESTION on the project (Inbox / needs-you).
    for _ in 0..2 {
        db.record_engine_event(
            &project,
            &Topic::Fleet,
            &EventKind::AgentAwaitingInput {
                run: run.clone(),
                detail: AwaitingDetail::Question,
            },
        )
        .unwrap();
    }
    let inbox = db.inbox(&project).unwrap();
    assert_eq!(inbox.len(), 1, "exactly one open QUESTION on the project");
    assert_eq!(inbox[0].condition.kind, ConditionKind::Question);
    assert_eq!(inbox[0].condition.on, EntityRef::Project(project.clone()));
    // Resuming (out of Awaiting) auto-resolves it — for a project-inhabited run as for a bead one.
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
    // Re-awaiting raises one again (idempotent, open_exists-guarded).
    db.record_engine_event(
        &project,
        &Topic::Fleet,
        &EventKind::AgentAwaitingInput {
            run: run.clone(),
            detail: AwaitingDetail::Question,
        },
    )
    .unwrap();
    assert_eq!(db.inbox(&project).unwrap().len(), 1, "re-await raises one");
    // A Permission / Menu await on the same bare run raises no condition.
    db.record_engine_event(
        &project,
        &Topic::Fleet,
        &EventKind::AgentRunStateChanged {
            run: run.clone(),
            run_state: orc_protocol::domain::RunState::Working,
        },
    )
    .unwrap();
    for detail in [
        AwaitingDetail::Permission,
        AwaitingDetail::Menu {
            options: vec![orc_protocol::domain::MenuOption {
                index: 0,
                label: "Yes".into(),
            }],
        },
    ] {
        db.record_engine_event(
            &project,
            &Topic::Fleet,
            &EventKind::AgentAwaitingInput {
                run: run.clone(),
                detail,
            },
        )
        .unwrap();
        assert!(
            db.inbox(&project).unwrap().is_empty(),
            "Permission/Menu emit no condition on a bare fleet run"
        );
    }
}

#[test]
fn a_capacity_condition_stays_ambient_fyi() {
    // The cap is enforced per project at dispatch (the fold's `ready` emits CAPACITY there — no
    // spawn-time fleet-singleton check exists); whatever emits it, the condition routes ambient:
    // not in the Inbox, not counted toward "Needs you".
    let mut db = db();
    let project = create_project(&mut db, "k1");
    let deltas = db
        .emit_condition(
            &project,
            ConditionKind::Capacity,
            &EntityRef::Project(project.clone()),
            None,
        )
        .unwrap();
    assert!(deltas.iter().any(|d| matches!(
        &d.event,
        EventKind::ConditionEmitted {
            kind: ConditionKind::Capacity,
            ..
        }
    )));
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
            cause: None,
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
            cause: None,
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

// ── The domain-signal review rails (wire-agent-domain-signals): the round bound at spawn + the
// one-verdict-per-run claim ─────────────────────────────────────────────────────────────────────────

#[test]
fn a_reviewer_spawn_binds_the_round_it_judges_and_other_runs_bind_none() {
    let mut db = db();
    let project = create_project(&mut db, "k-p");
    let goal = create_goal(&mut db, "k-g", &project);
    let bead = create_bead(&mut db, "k-b", &project, &goal);

    // The bead enters Reviewing — the authoritative round becomes 1 — BEFORE the reviewer spawns
    // (the fold's command order: SetBeadStatus(Reviewing), then Launch).
    db.apply_command(
        &key("k-reviewing"),
        &EntityCommand::SetBeadStatus {
            project: project.clone(),
            bead: bead.clone(),
            status: DomainStatusKind::Reviewing,
        },
    )
    .unwrap();
    let reviewer = RunId::new("run-reviewer");
    db.apply_spawn(
        &key("k-spawn-rev"),
        &reviewer,
        &EntityRef::Bead(bead.clone()),
        AgentRole::Reviewer,
        Harness::Fake,
    )
    .unwrap();
    // The reviewer is bound to the round it was launched to judge — the producer joins THIS record,
    // never the agent echoing a round.
    assert_eq!(db.bound_round(&reviewer).unwrap(), Some(1));

    // A non-review run binds no round (there is no review for it to close).
    let engineer = RunId::new("run-engineer");
    db.apply_spawn(
        &key("k-spawn-eng"),
        &engineer,
        &EntityRef::Bead(bead.clone()),
        AgentRole::Engineer,
        Harness::Fake,
    )
    .unwrap();
    assert_eq!(db.bound_round(&engineer).unwrap(), None);
    assert_eq!(db.bound_round(&RunId::new("run-unknown")).unwrap(), None);
}

#[test]
fn one_verdict_per_reviewer_run_holds_durably_across_a_restart() {
    // The claim is a durable uniqueness guarantee: the first producer wins, every re-read — in the
    // same daemon run or after a restart re-reads the transcript — produces nothing.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("orc.sqlite");
    let bead;
    let reviewer = RunId::new("run-reviewer");
    {
        let mut db = Db::open(&path).unwrap();
        let project = create_project(&mut db, "k-p");
        let goal = create_goal(&mut db, "k-g", &project);
        bead = create_bead(&mut db, "k-b", &project, &goal);
        db.apply_command(
            &key("k-reviewing"),
            &EntityCommand::SetBeadStatus {
                project: project.clone(),
                bead: bead.clone(),
                status: DomainStatusKind::Reviewing,
            },
        )
        .unwrap();
        db.apply_spawn(
            &key("k-spawn"),
            &reviewer,
            &EntityRef::Bead(bead.clone()),
            AgentRole::Reviewer,
            Harness::Fake,
        )
        .unwrap();
        assert!(
            db.claim_reviewer_verdict(&reviewer).unwrap(),
            "first claim wins"
        );
        assert!(
            !db.claim_reviewer_verdict(&reviewer).unwrap(),
            "a re-read claims nothing"
        );
    }
    // Restart: the claim survives — idempotent by construction, not by in-memory state.
    let mut db = Db::open(&path).unwrap();
    assert!(
        !db.claim_reviewer_verdict(&reviewer).unwrap(),
        "a transcript re-read across a restart cannot double-produce"
    );
    // The binding (and its bound round) also survives for the join.
    assert_eq!(db.bound_round(&reviewer).unwrap(), Some(1));
    // An unknown run can never claim (no fabricated verdicts for unbound runs).
    assert!(!db.claim_reviewer_verdict(&RunId::new("run-ghost")).unwrap());
}

// ── M2 — the durable goal-review round + the withheld-gate record ──────────────────────────────────

#[test]
fn the_goal_review_round_is_authoritative_increments_on_review_entry_and_binds_the_goal_reviewer() {
    // The goal-tier analog of the bead round: incremented on the non-Review → Review transition, and
    // the goal reviewer's spawn binds to it (the binding the producer joins so the verdict folds
    // live — it was warn-dropped on a NULL bound round before M2).
    let mut db = db();
    let project = create_project(&mut db, "k-p");
    let goal = create_goal(&mut db, "k-g", &project); // born at round 0 (phase Build)
    assert_eq!(db.goal_review_round(&goal).unwrap(), Some(0));

    // Enter Review → the authoritative round becomes 1 (before the reviewer spawns, in command order).
    db.apply_command(
        &key("k-review"),
        &EntityCommand::SetGoalPhase {
            project: project.clone(),
            goal: goal.clone(),
            phase: LifecyclePhase::Review,
        },
    )
    .unwrap();
    assert_eq!(db.goal_review_round(&goal).unwrap(), Some(1));

    let reviewer = RunId::new("run-goal-reviewer");
    db.apply_spawn(
        &key("k-spawn"),
        &reviewer,
        &EntityRef::Goal(goal.clone()),
        AgentRole::Reviewer,
        Harness::Fake,
    )
    .unwrap();
    assert_eq!(
        db.bound_round(&reviewer).unwrap(),
        Some(1),
        "the goal reviewer binds to the authoritative goal round"
    );

    // A bounce out of Review and back increments it again (mirrors the bead rule exactly).
    for (k, phase) in [
        ("k-dispatch", LifecyclePhase::Dispatch),
        ("k-review2", LifecyclePhase::Review),
    ] {
        db.apply_command(
            &key(k),
            &EntityCommand::SetGoalPhase {
                project: project.clone(),
                goal: goal.clone(),
                phase,
            },
        )
        .unwrap();
    }
    assert_eq!(db.goal_review_round(&goal).unwrap(), Some(2));
}

#[test]
fn a_withheld_gate_is_durable_survives_a_restart_and_releases() {
    // The gates-as-data record `add-restart-and-resume-continuity` rebuilds from: a withheld gate is
    // an authoritative row + activity event (the durable analog of conditions), so it survives a
    // daemon restart — the deployed in-memory merge bool was lost, stranding the bead in Reviewing.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("orc.sqlite");
    let project;
    let bead;
    {
        let mut db = Db::open(&path).unwrap();
        project = create_project(&mut db, "k-p");
        let goal = create_goal(&mut db, "k-g", &project);
        bead = create_bead(&mut db, "k-b", &project, &goal);
        let r = db
            .apply_command(
                &key("k-withhold"),
                &EntityCommand::WithholdGate {
                    project: project.clone(),
                    kind: orc_protocol::domain::GateKind::Merge,
                    on: EntityRef::Bead(bead.clone()),
                },
            )
            .unwrap();
        assert_eq!(r.outcome, CommandOutcome::Applied);
        assert!(matches!(
            r.deltas[0].event,
            EventKind::GateWithheld {
                kind: orc_protocol::domain::GateKind::Merge,
                ..
            }
        ));
        // At most one withheld gate per entity — a second withhold on the same entity is a no-op.
        let dup = db
            .apply_command(
                &key("k-withhold-2"),
                &EntityCommand::WithholdGate {
                    project: project.clone(),
                    kind: orc_protocol::domain::GateKind::Delivery,
                    on: EntityRef::Bead(bead.clone()),
                },
            )
            .unwrap();
        assert!(
            dup.deltas.is_empty(),
            "a second gate on the entity is a no-op"
        );
    }
    // Restart: the durable record survives (what continuity hydrates the in-flight gate from).
    let mut db = Db::open(&path).unwrap();
    let withheld = db.withheld_gates(&project).unwrap();
    assert_eq!(
        withheld,
        vec![(
            orc_protocol::domain::GateKind::Merge,
            EntityRef::Bead(bead.clone())
        )],
        "the withheld merge gate survives the restart"
    );
    // The release deletes the record + appends GateReleased; a no-op release appends nothing.
    let released = db
        .apply_command(
            &key("k-release"),
            &EntityCommand::ReleaseGate {
                project: project.clone(),
                kind: orc_protocol::domain::GateKind::Merge,
                on: EntityRef::Bead(bead.clone()),
            },
        )
        .unwrap();
    assert!(matches!(
        released.deltas[0].event,
        EventKind::GateReleased { .. }
    ));
    assert!(db.withheld_gates(&project).unwrap().is_empty());
    let noop = db
        .apply_command(
            &key("k-release-2"),
            &EntityCommand::ReleaseGate {
                project: project.clone(),
                kind: orc_protocol::domain::GateKind::Merge,
                on: EntityRef::Bead(bead.clone()),
            },
        )
        .unwrap();
    assert!(noop.deltas.is_empty(), "a no-op release appends nothing");
}
