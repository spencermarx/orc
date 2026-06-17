//! **Restart and resume continuity** — the rebuild proven without the live daemon: the
//! **`hydration == live-fold`** equivalence property (the rebuild analog of read-projections'
//! rebuild==incremental), plus the durable crash-window reads the fleet reconcile consumes.
//!
//! The live path drives entity-lifecycle commands through the **real transactional seam** (writing
//! the authoritative columns) while folding each resulting activity event into a live
//! [`OrchestrationState`]; the rebuild then **hydrates** a fresh state from those same durable
//! columns. Asserting the two states are equal proves hydration reconstructs exactly what the fold
//! built — without ever replaying the activity log through the live fold. Real SQLite, fixed clock,
//! no sleeps.

use orc_engine::{orchestration, OrchestrationConfig, OrchestrationState};
use orc_protocol::domain::{
    AgentRole, ConditionKind, DomainStatusKind, EntityCommand, EntityRef, EventKind, GateKind,
    Harness, IdempotencyKey, InvolveOverrides, LifecyclePhase, ProjectId, RunId, WorkerSignal,
    WorkspaceId,
};
use orc_store::{Db, FixedClock, SYSTEM_WORKSPACE_ID};

fn db() -> Db {
    Db::open_in_memory_with_clock(Box::new(FixedClock::at(1_000))).unwrap()
}

fn key(s: &str) -> IdempotencyKey {
    IdempotencyKey::new(s)
}

/// Apply one entity command through the **real seam** (durable columns) AND fold every resulting
/// activity event into the live read model — exactly what the deployed `apply_entity` does.
fn apply(db: &mut Db, orch: &mut OrchestrationState, k: &str, cmd: &EntityCommand) {
    let applied = db.apply_command(&key(k), cmd).unwrap();
    for delta in applied.deltas {
        orchestration::activity(orch, project_of(&delta.event, cmd), delta.event, 0);
    }
}

/// The project an event/command is scoped to (the command names it; a creation event carries the
/// minted id).
fn project_of(event: &EventKind, cmd: &EntityCommand) -> ProjectId {
    if let EventKind::ProjectCreated { project, .. } = event {
        return project.clone();
    }
    cmd.project()
        .cloned()
        .unwrap_or_else(|| ProjectId::new("proj-system"))
}

/// Build the live state by driving a scenario through the seam + fold, returning the live state, the
/// db (now carrying the durable record), and the minted project id.
fn run_scenario(config: OrchestrationConfig) -> (OrchestrationState, Db, ProjectId) {
    let mut db = db();
    let mut orch = OrchestrationState::default();

    // Create the project, then configure both the project's fold config (the loader's seed).
    let applied = db
        .apply_command(
            &key("k-project"),
            &EntityCommand::CreateProject {
                workspace: WorkspaceId::new(SYSTEM_WORKSPACE_ID),
                name: "live".into(),
                repo_path: "/tmp/repo".into(),
                worktree_root: "/tmp/worktrees".into(),
                default_branch: None,
            },
        )
        .unwrap();
    let project = match &applied.deltas[0].event {
        EventKind::ProjectCreated { project, .. } => project.clone(),
        other => panic!("expected ProjectCreated, got {other:?}"),
    };
    orchestration::activity(
        &mut orch,
        project.clone(),
        applied.deltas[0].event.clone(),
        0,
    );
    orch.configure(project.clone(), config);

    // A goal with two beads: one mid-review (round 1), one assigned (dispatched), plus a withheld
    // merge gate and an open question — a representative slice of in-flight orchestration state.
    let goal;
    {
        let applied = db
            .apply_command(
                &key("k-goal"),
                &EntityCommand::CreateGoal {
                    project: project.clone(),
                    name: "g".into(),
                    branch: "orc/goal/g".into(),
                    phase: LifecyclePhase::Build,
                    involve: InvolveOverrides::default(),
                    planning_seed: None,
                },
            )
            .unwrap();
        goal = match &applied.deltas[0].event {
            EventKind::GoalCreated { goal, .. } => goal.clone(),
            other => panic!("expected GoalCreated, got {other:?}"),
        };
        orchestration::activity(
            &mut orch,
            project.clone(),
            applied.deltas[0].event.clone(),
            0,
        );
    }

    let mut beads = Vec::new();
    for (k, title) in [("k-b1", "review me"), ("k-b2", "build me")] {
        let applied = db
            .apply_command(
                &key(k),
                &EntityCommand::CreateBead {
                    project: project.clone(),
                    goal: goal.clone(),
                    title: title.into(),
                    description: format!("description of {title}"),
                    acceptance_criteria: "ac".into(),
                },
            )
            .unwrap();
        let bead = match &applied.deltas[0].event {
            EventKind::BeadCreated { bead, .. } => bead.clone(),
            other => panic!("expected BeadCreated, got {other:?}"),
        };
        orchestration::activity(
            &mut orch,
            project.clone(),
            applied.deltas[0].event.clone(),
            0,
        );
        beads.push(bead);
    }
    let (b1, b2) = (beads[0].clone(), beads[1].clone());

    // b1 → Reviewing (round 1), then a withheld merge gate on it.
    apply(
        &mut db,
        &mut orch,
        "k-b1-review",
        &EntityCommand::SetBeadStatus {
            project: project.clone(),
            bead: b1.clone(),
            status: DomainStatusKind::Reviewing,
        },
    );
    apply(
        &mut db,
        &mut orch,
        "k-b1-gate",
        &EntityCommand::WithholdGate {
            project: project.clone(),
            kind: GateKind::Merge,
            on: EntityRef::Bead(b1.clone()),
        },
    );
    // b2 → assigned + Building (the dispatched in-flight posture).
    apply(
        &mut db,
        &mut orch,
        "k-b2-assign",
        &EntityCommand::AssignBead {
            project: project.clone(),
            bead: b2.clone(),
            run: Some(RunId::new("run-eng-b2")),
        },
    );
    apply(
        &mut db,
        &mut orch,
        "k-b2-build",
        &EntityCommand::SetBeadStatus {
            project: project.clone(),
            bead: b2.clone(),
            status: DomainStatusKind::Building,
        },
    );
    // An open QUESTION on b2 (a needs-you condition the rebuild must restore).
    apply(
        &mut db,
        &mut orch,
        "k-b2-q",
        &EntityCommand::EmitCondition {
            project: project.clone(),
            kind: ConditionKind::Question,
            on: EntityRef::Bead(b2.clone()),
            detail: Some("which db?".into()),
            cause: None,
        },
    );
    // Advance the goal into Review (the authoritative goal round → 1).
    apply(
        &mut db,
        &mut orch,
        "k-goal-review",
        &EntityCommand::SetGoalPhase {
            project: project.clone(),
            goal: goal.clone(),
            phase: LifecyclePhase::Review,
        },
    );

    (orch, db, project)
}

#[test]
fn hydration_equals_the_live_fold() {
    let config = OrchestrationConfig {
        harness: Harness::Fake,
        ..OrchestrationConfig::default()
    };
    let (live, db, project) = run_scenario(config.clone());

    // The rebuild: a fresh state, the project re-configured (the loader's boot seed), then hydrated
    // from the durable record — NEVER by replaying the activity log through the live fold.
    let mut rebuilt = OrchestrationState::default();
    rebuilt.configure(project.clone(), config);
    let hydration = db.hydrate_orchestration().unwrap();
    rebuilt.hydrate(hydration);

    assert_eq!(
        live, rebuilt,
        "the hydrated state must equal the pre-restart fold state (rebuild == live)"
    );
}

#[test]
fn hydration_plus_reconcile_restores_a_live_captain_run() {
    // The Captain (the only agent of the captain↔project tier) inhabits the goal and its `goal.run`
    // (the run `execute_delivery` drives) is set in the live fold when it signals (role==Captain).
    // That run is NOT a durable goal column — hydration restores everything else; the **fleet
    // reconcile** restores the live Captain's run (set_goal_run). The rebuild (hydrate + reconcile)
    // must equal the pre-restart live fold — the equivalence property, now covering a live Captain.
    let config = OrchestrationConfig {
        harness: Harness::Fake,
        ..OrchestrationConfig::default()
    };
    let (mut live, db, project) = run_scenario(config.clone());
    let goal = db.goals(&project).unwrap()[0].id.clone();
    // A live Captain signals on the goal → the live fold binds goal.run by role (C1).
    let captain = RunId::new("run-captain");
    orchestration::worker(
        &mut live,
        captain.clone(),
        AgentRole::Captain,
        EntityRef::Goal(goal.clone()),
        WorkerSignal::Working,
        0,
    );
    assert_eq!(
        live.goal_run(&goal),
        Some(captain.clone()),
        "the live fold binds goal.run to the Captain"
    );

    // The rebuild: hydrate from the durable record (goal.run is not durable → None), THEN the fleet
    // reconcile restores the live Captain's run, exactly as the deployed boot slot does.
    let mut rebuilt = OrchestrationState::default();
    rebuilt.configure(project.clone(), config);
    rebuilt.hydrate(db.hydrate_orchestration().unwrap());
    rebuilt.set_goal_run(&goal, captain);

    assert_eq!(
        live, rebuilt,
        "hydration + the fleet reconcile's Captain restore == the live fold (with a live Captain)"
    );
}

#[test]
fn the_fleet_reconcile_reads_a_run_binding_role_and_bound_round() {
    // The fleet reconcile keys off `run_binding.role` (new in v6) to restore a live run's posture.
    let (_, mut db, project) = run_scenario(OrchestrationConfig::default());
    let goal = db.goals(&project).unwrap()[0].id.clone();

    // A goal reviewer spawned onto the goal binds its role + the goal round (1, after Review entry).
    let reviewer = RunId::new("run-goal-reviewer");
    db.apply_spawn(
        &key("k-spawn-goal-rev"),
        &reviewer,
        &EntityRef::Goal(goal.clone()),
        AgentRole::Reviewer,
        Harness::Fake,
    )
    .unwrap();
    let binding = db.run_binding(&reviewer).unwrap().expect("bound");
    assert_eq!(binding.role, Some(AgentRole::Reviewer));
    assert_eq!(binding.entity, EntityRef::Goal(goal));
    assert_eq!(binding.bound_round, Some(1));
    assert!(!binding.verdict_produced);
}

#[test]
fn an_orphaned_reviewer_verdict_is_surfaced_as_a_crash_window() {
    // A reviewer claims its verdict (durably) but the daemon crashes before the outcome commits: the
    // bead is still Reviewing with NO valid outcome (no merge intent, no withheld gate, no
    // escalation). The rebuild detects the window. A fresh Reviewing bead with no gate isolates it.
    let (_, mut db, project) = run_scenario(OrchestrationConfig::default());
    let goal = db.goals(&project).unwrap()[0].id.clone();
    let applied = db
        .apply_command(
            &key("k-b3"),
            &EntityCommand::CreateBead {
                project: project.clone(),
                goal: goal.clone(),
                title: "orphan".into(),
                description: "d".into(),
                acceptance_criteria: "ac".into(),
            },
        )
        .unwrap();
    let b1 = match &applied.deltas[0].event {
        EventKind::BeadCreated { bead, .. } => bead.clone(),
        other => panic!("expected BeadCreated, got {other:?}"),
    };
    db.apply_command(
        &key("k-b3-review"),
        &EntityCommand::SetBeadStatus {
            project: project.clone(),
            bead: b1.clone(),
            status: DomainStatusKind::Reviewing,
        },
    )
    .unwrap();
    let reviewer = RunId::new("run-rev-b1");
    db.apply_spawn(
        &key("k-spawn-rev-b1"),
        &reviewer,
        &EntityRef::Bead(b1.clone()),
        AgentRole::Reviewer,
        Harness::Fake,
    )
    .unwrap();
    // No orphan yet (the verdict has not been claimed).
    assert!(db.orphaned_reviewer_verdicts().unwrap().is_empty());
    // Claim the verdict (durable) but commit no outcome — the crash window.
    assert!(db.claim_reviewer_verdict(&reviewer).unwrap());
    let orphans = db.orphaned_reviewer_verdicts().unwrap();
    assert_eq!(
        orphans.len(),
        1,
        "the claimed-but-unapplied verdict is surfaced"
    );
    assert_eq!(orphans[0].0, reviewer);
    assert_eq!(orphans[0].1, project);
    assert_eq!(orphans[0].2, EntityRef::Bead(b1));
}
