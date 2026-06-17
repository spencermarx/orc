//! Phase 3a — the **orchestration fold** driven through the real `orc_engine::fold` entry point, pure
//! and table-driven (zero I/O). Proves: `WorkerSignal` ingestion (all variants) at **both** tiers;
//! dispatch + wave under the cap; the bounded review loop + down-channel reset + single escalation; the
//! goal-review gate; conflict-resolver + rebase; delivery; the configurable phases-as-data rail; and —
//! exhaustively — that the **single safety-net chokepoint** escalates under every posture × signal.

use orc_engine::{
    fold, EngineCommand, EngineEvent, EngineState, FleetState, GitOp, Hook, InvolveGate,
    MergeAttempt, OrchestrationConfig, OrchestrationState, ReviewVerdict,
};
use orc_protocol::domain::{
    AgentCommand, AgentRole, AutoResolveTrigger, AutonomyPosture, BeadId, CommandKind,
    ConditionCause, ConditionId, ConditionKind, DomainStatus, DomainStatusKind, EntityCommand,
    EntityRef, EventKind, FoundKind, GateKind, GoalId, Harness, LifecyclePhase, Plan, PlanMode,
    PlannedBead, ProjectId, RunId, WorkerSignal,
};

// ── Phase 3b board helpers ────────────────────────────────────────────────────────────────────────────

/// A plan fixture: each `(key, deps)` becomes a `PlannedBead` with real (non-empty) detail.
fn plan_v(beads: &[(&str, &[&str])]) -> Plan {
    Plan {
        version: 0, // the fold overwrites this with its authoritative version
        mode: PlanMode::Draft,
        beads: beads
            .iter()
            .map(|(key, deps)| PlannedBead {
                key: (*key).to_owned(),
                title: format!("bead {key}"),
                description: format!("do {key}"),
                acceptance_criteria: format!("{key} is done"),
                depends_on: deps.iter().map(|d| (*d).to_owned()).collect(),
            })
            .collect(),
        decision_points: vec![],
    }
}

fn plan_synth(plan: Plan) -> EngineEvent {
    EngineEvent::PlanSynthesized {
        goal: gid(),
        plan,
        now_ms: 0,
    }
}

fn emits_launch_roster(cmds: &[EngineCommand]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, EngineCommand::LaunchRoster { .. }))
}

fn emits_decompose(cmds: &[EngineCommand]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, EngineCommand::DecomposePlan { .. }))
}

fn emits_plan_artifact(cmds: &[EngineCommand]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, EngineCommand::PlanArtifact { .. }))
}

fn emits_reap_board(cmds: &[EngineCommand]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, EngineCommand::ReapBoard { .. }))
}

// ── Fixtures ──────────────────────────────────────────────────────────────────────────────────────────

fn pid() -> ProjectId {
    ProjectId::new("p1")
}
fn gid() -> GoalId {
    GoalId::new("g1")
}
fn bead(id: &str) -> BeadId {
    BeadId::new(id)
}

fn cfg() -> OrchestrationConfig {
    OrchestrationConfig {
        harness: Harness::Fake,
        ..OrchestrationConfig::default()
    }
}

fn yolo_cfg() -> OrchestrationConfig {
    OrchestrationConfig {
        harness: Harness::Fake,
        posture: AutonomyPosture::Yolo,
        ..OrchestrationConfig::default()
    }
}

fn act(event: EventKind) -> EngineEvent {
    EngineEvent::Activity {
        project: pid(),
        event,
        now_ms: 0,
    }
}

/// A seeded engine state: a configured project + a goal (in `phase`), with the given beads created.
fn seeded(config: OrchestrationConfig, phase: LifecyclePhase, beads: &[&str]) -> EngineState {
    let mut orch = OrchestrationState::default();
    orch.configure(pid(), config);
    let mut state = EngineState::new(FleetState::default(), orch);
    state = fold(
        &state,
        act(EventKind::GoalCreated {
            goal: gid(),
            project: pid(),
            name: "g".into(),
            branch: "goal/g".into(),
            phase,
            involve: Default::default(),
            planning_seed: None,
        }),
    )
    .0;
    for b in beads {
        state = fold(
            &state,
            act(EventKind::BeadCreated {
                bead: bead(b),
                goal: gid(),
                project: pid(),
                title: format!("bead {b}"),
                description: format!("description of {b}"),
                acceptance_criteria: format!("acceptance for {b}"),
            }),
        )
        .0;
    }
    state
}

fn worker_on_bead(b: &str, signal: WorkerSignal) -> EngineEvent {
    EngineEvent::Worker {
        run: RunId::new(format!("run-{b}")),
        role: AgentRole::Engineer,
        on: EntityRef::Bead(bead(b)),
        signal,
        now_ms: 0,
    }
}

/// Does a command list contain an `EmitCondition` of `kind` (on any entity)?
fn emits_condition(cmds: &[EngineCommand], kind: ConditionKind) -> bool {
    cmds.iter().any(|c| {
        matches!(c, EngineCommand::Domain(CommandKind::Entity(EntityCommand::EmitCondition { kind: k, .. })) if *k == kind)
    })
}

fn emits_set_status(cmds: &[EngineCommand], status: DomainStatusKind) -> bool {
    cmds.iter().any(|c| {
        matches!(c, EngineCommand::Domain(CommandKind::Entity(EntityCommand::SetBeadStatus { status: s, .. })) if *s == status)
    })
}

fn emits_launch(cmds: &[EngineCommand], role: AgentRole) -> bool {
    cmds.iter().any(
        |c| matches!(c, EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::Launch { role: r, .. })) if *r == role),
    )
}

fn emits_set_goal_phase(cmds: &[EngineCommand], phase: LifecyclePhase) -> bool {
    cmds.iter().any(
        |c| matches!(c, EngineCommand::Domain(CommandKind::Entity(EntityCommand::SetGoalPhase { phase: p, .. })) if *p == phase),
    )
}

fn emits_withhold(cmds: &[EngineCommand], kind: GateKind) -> bool {
    cmds.iter().any(
        |c| matches!(c, EngineCommand::Domain(CommandKind::Entity(EntityCommand::WithholdGate { kind: k, .. })) if *k == kind),
    )
}

fn emits_release(cmds: &[EngineCommand], kind: GateKind) -> bool {
    cmds.iter().any(
        |c| matches!(c, EngineCommand::Domain(CommandKind::Entity(EntityCommand::ReleaseGate { kind: k, .. })) if *k == kind),
    )
}

fn emits_ff_merge(cmds: &[EngineCommand]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, EngineCommand::Git(GitOp::FfMerge { .. })))
}

/// A goal reviewer launch carrying a non-empty kickoff (never `None` — a real reviewer would park).
fn launches_reviewer_with_kickoff(cmds: &[EngineCommand]) -> bool {
    cmds.iter().any(|c| {
        matches!(
            c,
            EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::Launch {
                role: AgentRole::Reviewer,
                kickoff: Some(k),
                ..
            })) if !k.is_empty()
        )
    })
}

/// Simulate the transactional seam's **fold-back**: feed the activity events a fold-emitted entity
/// command produces back into the fold, so read-model projections (open conditions, withheld gates,
/// phases, statuses) advance exactly as they do in the deployed `apply_entity` loop. Gates and
/// conditions are durable records — their read-model only updates on the round-tripped event, so a
/// pure-fold test that withholds then releases must settle in between (the deployed api does this via
/// the seam). Mirrors the api's "feed each resulting activity event back into the fold".
fn settle(mut state: EngineState, project: &ProjectId, cmds: &[EngineCommand]) -> EngineState {
    for cmd in cmds {
        if let EngineCommand::Domain(CommandKind::Entity(ec)) = cmd {
            if let Some(event) = entity_event(ec) {
                state = fold(
                    &state,
                    EngineEvent::Activity {
                        project: project.clone(),
                        event,
                        now_ms: 0,
                    },
                )
                .0;
            }
        }
    }
    state
}

/// The activity event a fold-emitted entity command materializes into (the subset the read-model
/// projections fold). Mirrors the seam's `build`.
fn entity_event(ec: &EntityCommand) -> Option<EventKind> {
    match ec {
        EntityCommand::EmitCondition {
            kind,
            on,
            detail,
            cause,
            ..
        } => Some(EventKind::ConditionEmitted {
            condition: ConditionId::new("c-test"),
            kind: *kind,
            on: on.clone(),
            detail: detail.clone(),
            cause: *cause,
        }),
        EntityCommand::ResolveCondition { trigger, on, .. } => Some(EventKind::ConditionResolved {
            trigger: *trigger,
            on: on.clone(),
        }),
        EntityCommand::WithholdGate { kind, on, .. } => Some(EventKind::GateWithheld {
            kind: *kind,
            on: on.clone(),
        }),
        EntityCommand::ReleaseGate { kind, on, .. } => Some(EventKind::GateReleased {
            kind: *kind,
            on: on.clone(),
        }),
        EntityCommand::SetGoalPhase { goal, phase, .. } => Some(EventKind::GoalPhaseSet {
            goal: goal.clone(),
            phase: *phase,
        }),
        EntityCommand::SetBeadStatus { bead, status, .. } => Some(EventKind::BeadStatusSet {
            bead: bead.clone(),
            // The command stays round-erased; the event is round-bearing. This test simulator lifts
            // a `Reviewing` to round 1 (the store seam reads the authoritative column in production).
            status: match status {
                DomainStatusKind::Reviewing => DomainStatus::Reviewing { round: 1 },
                DomainStatusKind::Building => DomainStatus::Building,
                DomainStatusKind::Question => DomainStatus::Question,
                DomainStatusKind::Blocked => DomainStatus::Blocked,
                DomainStatusKind::Resolving => DomainStatus::Resolving,
                DomainStatusKind::Pending => DomainStatus::Pending,
                DomainStatusKind::Paused => DomainStatus::Paused,
                DomainStatusKind::Done => DomainStatus::Done,
            },
        }),
        _ => None,
    }
}

// ── §1.2 / §2.4 — WorkerSignal ingestion: every variant has a defined fold ────────────────────────────

#[test]
fn working_signal_records_progress_without_a_command() {
    let s = seeded(cfg(), LifecyclePhase::Build, &["b1"]);
    let (_, cmds) = fold(&s, worker_on_bead("b1", WorkerSignal::Working));
    assert!(cmds.is_empty(), "Working is progress-only (no command)");
}

#[test]
fn needs_review_enters_review_and_launches_a_reviewer() {
    let s = seeded(cfg(), LifecyclePhase::Build, &["b1"]);
    let (_, cmds) = fold(&s, worker_on_bead("b1", WorkerSignal::NeedsReview));
    assert!(emits_set_status(&cmds, DomainStatusKind::Reviewing));
    assert!(emits_launch(&cmds, AgentRole::Reviewer));
}

#[test]
fn question_surfaces_a_question_condition_with_text() {
    let s = seeded(cfg(), LifecyclePhase::Build, &["b1"]);
    let (_, cmds) = fold(
        &s,
        worker_on_bead(
            "b1",
            WorkerSignal::Question {
                text: "which db?".into(),
            },
        ),
    );
    assert!(emits_set_status(&cmds, DomainStatusKind::Question));
    assert!(cmds.iter().any(|c| matches!(
        c,
        EngineCommand::Domain(CommandKind::Entity(EntityCommand::EmitCondition {
            kind: ConditionKind::Question,
            detail: Some(t),
            ..
        })) if t == "which db?"
    )));
}

#[test]
fn blocked_surfaces_a_blocked_condition_with_reason() {
    let s = seeded(cfg(), LifecyclePhase::Build, &["b1"]);
    let (_, cmds) = fold(
        &s,
        worker_on_bead(
            "b1",
            WorkerSignal::Blocked {
                reason: "waiting on schema".into(),
            },
        ),
    );
    assert!(emits_set_status(&cmds, DomainStatusKind::Blocked));
    assert!(emits_condition(&cmds, ConditionKind::Blocked));
}

#[test]
fn found_out_of_scope_creates_a_bead_and_escalates() {
    let s = seeded(cfg(), LifecyclePhase::Build, &["b1"]);
    let (_, cmds) = fold(
        &s,
        worker_on_bead(
            "b1",
            WorkerSignal::Found {
                kind: FoundKind::OutOfScope,
                detail: "auth module needs migrating".into(),
            },
        ),
    );
    assert!(cmds.iter().any(|c| matches!(
        c,
        EngineCommand::Domain(CommandKind::Entity(EntityCommand::CreateBead { title, .. })) if title == "auth module needs migrating"
    )));
    assert!(emits_condition(&cmds, ConditionKind::Escalation));
}

#[test]
fn found_plan_issue_invalidates_the_plan_and_re_enters_plan() {
    let s = seeded(cfg(), LifecyclePhase::Build, &["b1"]);
    let (_, cmds) = fold(
        &s,
        worker_on_bead(
            "b1",
            WorkerSignal::Found {
                kind: FoundKind::PlanIssue,
                detail: "the chosen API is deprecated".into(),
            },
        ),
    );
    assert!(emits_condition(&cmds, ConditionKind::PlanInvalidated));
    assert!(emits_set_goal_phase(&cmds, LifecyclePhase::Plan));
}

// ── §1.3 — both tiers from one parametric protocol (a captain signals like a bead) ────────────────────

#[test]
fn a_goal_signals_up_to_its_project_orchestrator_like_a_bead_to_its_captain() {
    // The captain (goal) tier folds through the same machinery, keyed by the inhabited entity.
    let s = seeded(cfg(), LifecyclePhase::Build, &[]);
    let goal_worker = |signal| EngineEvent::Worker {
        run: RunId::new("captain-run"),
        role: AgentRole::Captain,
        on: EntityRef::Goal(gid()),
        signal,
        now_ms: 0,
    };
    // Completed at the goal tier surfaces GOAL_COMPLETE (the project orchestrator's FYI).
    let (_, done) = fold(&s, goal_worker(WorkerSignal::Completed));
    assert!(emits_condition(&done, ConditionKind::GoalComplete));
    // Blocked at the goal tier escalates through the SAME safety net as a bead's block.
    let (_, blocked) = fold(
        &s,
        goal_worker(WorkerSignal::Blocked {
            reason: "infra down".into(),
        }),
    );
    assert!(emits_condition(&blocked, ConditionKind::Blocked));
    // A plan issue at the goal tier re-plans.
    let (_, found) = fold(
        &s,
        goal_worker(WorkerSignal::Found {
            kind: FoundKind::PlanIssue,
            detail: "scope wrong".into(),
        }),
    );
    assert!(emits_condition(&found, ConditionKind::PlanInvalidated));
    assert!(emits_set_goal_phase(&found, LifecyclePhase::Plan));
}

// ── §3 — dispatch under the cap + wave ────────────────────────────────────────────────────────────────

/// Count the engineer launches in a command list.
fn engineer_launches(cmds: &[EngineCommand]) -> usize {
    cmds.iter()
        .filter(|c| {
            matches!(
                c,
                EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::Launch {
                    role: AgentRole::Engineer,
                    ..
                }))
            )
        })
        .count()
}

#[test]
fn ready_beads_dispatch_engineers_under_the_per_project_cap_and_throttle_over_it() {
    // Worker cap 2 from THE PROJECT'S resolved config (no fleet singleton); three ready beads →
    // two engineers launched, the third throttled (CAPACITY). YOLO so the dispatch gate proceeds
    // (the gate is exercised separately by `dispatch_gate_withholds_and_releases_on_approve`).
    let mut orch = OrchestrationState::default();
    orch.configure(
        pid(),
        OrchestrationConfig {
            max_workers: 2,
            ..yolo_cfg()
        },
    );
    let mut state = EngineState::new(FleetState::default(), orch);
    state = fold(
        &state,
        act(EventKind::GoalCreated {
            goal: gid(),
            project: pid(),
            name: "g".into(),
            branch: "goal/g".into(),
            phase: LifecyclePhase::Dispatch,
            involve: Default::default(),
            planning_seed: None,
        }),
    )
    .0;
    for b in ["b1", "b2", "b3"] {
        state = fold(
            &state,
            act(EventKind::BeadCreated {
                bead: bead(b),
                goal: gid(),
                project: pid(),
                title: b.into(),
                description: String::new(),
                acceptance_criteria: String::new(),
            }),
        )
        .0;
    }
    let (_, cmds) = fold(
        &state,
        EngineEvent::Ready {
            project: pid(),
            beads: vec![bead("b1"), bead("b2"), bead("b3")],
            now_ms: 0,
        },
    );
    assert_eq!(
        engineer_launches(&cmds),
        2,
        "only the cap's worth of engineers launch"
    );
    assert!(
        emits_condition(&cmds, ConditionKind::Capacity),
        "the third throttles"
    );
}

#[test]
fn two_projects_with_different_caps_are_each_honored() {
    // The cap lives on EACH project's config — never a fleet singleton: project A (cap 1) and
    // project B (cap 3) dispatch from the same engine state, each under its own cap.
    let a = ProjectId::new("proj-a");
    let b = ProjectId::new("proj-b");
    let mut orch = OrchestrationState::default();
    orch.configure(
        a.clone(),
        OrchestrationConfig {
            max_workers: 1,
            ..yolo_cfg()
        },
    );
    orch.configure(
        b.clone(),
        OrchestrationConfig {
            max_workers: 3,
            ..yolo_cfg()
        },
    );
    let mut state = EngineState::new(FleetState::default(), orch);
    for (project, goal) in [(&a, "goal-a"), (&b, "goal-b")] {
        state = fold(
            &state,
            EngineEvent::Activity {
                project: project.clone(),
                event: EventKind::GoalCreated {
                    goal: GoalId::new(goal),
                    project: project.clone(),
                    name: goal.into(),
                    branch: format!("goal/{goal}"),
                    phase: LifecyclePhase::Dispatch,
                    involve: Default::default(),
                    planning_seed: None,
                },
                now_ms: 0,
            },
        )
        .0;
        for i in 1..=3 {
            state = fold(
                &state,
                EngineEvent::Activity {
                    project: project.clone(),
                    event: EventKind::BeadCreated {
                        bead: BeadId::new(format!("{goal}-b{i}")),
                        goal: GoalId::new(goal),
                        project: project.clone(),
                        title: format!("b{i}"),
                        description: String::new(),
                        acceptance_criteria: String::new(),
                    },
                    now_ms: 0,
                },
            )
            .0;
        }
    }
    // Project A: cap 1 → one launch, the rest throttle.
    let (state, cmds_a) = fold(
        &state,
        EngineEvent::Ready {
            project: a.clone(),
            beads: (1..=3)
                .map(|i| BeadId::new(format!("goal-a-b{i}")))
                .collect(),
            now_ms: 0,
        },
    );
    assert_eq!(
        engineer_launches(&cmds_a),
        1,
        "project A honors ITS cap of 1"
    );
    assert!(emits_condition(&cmds_a, ConditionKind::Capacity));
    // Project B: cap 3 → all three launch — project A's dispatch never counted against it.
    let (_, cmds_b) = fold(
        &state,
        EngineEvent::Ready {
            project: b.clone(),
            beads: (1..=3)
                .map(|i| BeadId::new(format!("goal-b-b{i}")))
                .collect(),
            now_ms: 0,
        },
    );
    assert_eq!(
        engineer_launches(&cmds_b),
        3,
        "project B honors ITS cap of 3"
    );
    assert!(!emits_condition(&cmds_b, ConditionKind::Capacity));
}

#[test]
fn a_completed_bead_re_waves_ready() {
    let s = seeded(cfg(), LifecyclePhase::Build, &["b1", "b2"]);
    // b1 reaching Done re-evaluates ready (wave dispatch of newly-unblocked dependents).
    let (_, cmds) = fold(
        &s,
        act(EventKind::BeadStatusSet {
            bead: bead("b1"),
            status: DomainStatus::Done,
        }),
    );
    assert!(cmds
        .iter()
        .any(|c| matches!(c, EngineCommand::EvaluateReady { .. })));
}

// ── §4 — the bounded review loop, down-channel reset, single escalation, goal-review gate ─────────────

fn reviewed(on: EntityRef, verdict: ReviewVerdict, round: u32) -> EngineEvent {
    EngineEvent::Reviewed {
        run: RunId::new("rev-1"),
        on,
        verdict,
        round,
        now_ms: 0,
    }
}

/// Advance a bead's read-model review round to `n` and leave it in Reviewing — the same
/// non-Reviewing → Reviewing transitions the live path folds (the store's authoritative rule).
fn in_review_round(mut s: EngineState, b: &str, n: u32) -> EngineState {
    for i in 0..n {
        if i > 0 {
            s = fold(
                &s,
                act(EventKind::BeadStatusSet {
                    bead: bead(b),
                    status: DomainStatus::Building,
                }),
            )
            .0;
        }
        s = fold(
            &s,
            act(EventKind::BeadStatusSet {
                bead: bead(b),
                status: DomainStatus::Reviewing { round: 1 },
            }),
        )
        .0;
    }
    s
}

/// Does a command list reap `run` via the existing Halt path?
fn reaps_run(cmds: &[EngineCommand], run: &str) -> bool {
    cmds.iter().any(|c| {
        matches!(c, EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::Halt { run: r })) if r.as_str() == run)
    })
}

#[test]
fn approved_review_ff_merges_under_an_auto_merge_posture_and_reaps_the_reviewer() {
    let s = in_review_round(seeded(yolo_cfg(), LifecyclePhase::Build, &["b1"]), "b1", 1);
    let (_, cmds) = fold(
        &s,
        reviewed(EntityRef::Bead(bead("b1")), ReviewVerdict::Approved, 1),
    );
    assert!(cmds
        .iter()
        .any(|c| matches!(c, EngineCommand::Git(GitOp::FfMerge { .. }))));
    // The verdict consumes its ephemeral reviewer — reaped via the existing Halt path.
    assert!(reaps_run(&cmds, "rev-1"));
}

#[test]
fn changes_requested_delivers_feedback_resets_to_building_and_reaps_the_superseded_reviewer() {
    // The bead must be assigned so feedback is delivered down-channel.
    let mut s = seeded(cfg(), LifecyclePhase::Build, &["b1"]);
    s = fold(
        &s,
        act(EventKind::BeadAssigned {
            bead: bead("b1"),
            run: Some(RunId::new("eng-1")),
        }),
    )
    .0;
    s = in_review_round(s, "b1", 1);
    let (_, cmds) = fold(
        &s,
        reviewed(
            EntityRef::Bead(bead("b1")),
            ReviewVerdict::ChangesRequested {
                feedback: "tighten the types".into(),
            },
            1,
        ),
    );
    // The loop CLOSES: feedback delivered (SendPrompt) + bead reset to Building.
    assert!(cmds.iter().any(|c| matches!(
        c,
        EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::SendPrompt { run, text }))
            if run.as_str() == "eng-1" && text.contains("tighten the types")
    )));
    assert!(emits_set_status(&cmds, DomainStatusKind::Building));
    // No leaked round-N reviewer emitting into round N+1: the superseded reviewer is reaped.
    assert!(reaps_run(&cmds, "rev-1"));
}

#[test]
fn a_stale_round_verdict_is_dropped() {
    // The round advanced past the one this reviewer was spawned to judge (bound 1, current 2): the
    // verdict is DROPPED — no merge, no feedback, no status change, nothing (it can never merge the
    // wrong round). The duplicate/replay case is the producer's one-verdict-per-run claim.
    let s = in_review_round(seeded(yolo_cfg(), LifecyclePhase::Build, &["b1"]), "b1", 2);
    let (next, cmds) = fold(
        &s,
        reviewed(EntityRef::Bead(bead("b1")), ReviewVerdict::Approved, 1),
    );
    assert!(
        cmds.is_empty(),
        "a stale verdict folds to nothing: {cmds:?}"
    );
    assert_eq!(
        next.orch.bead_status(&bead("b1")),
        Some(DomainStatusKind::Reviewing)
    );
    // The current-round verdict still lands normally afterwards.
    let (_, cmds) = fold(
        &next,
        reviewed(EntityRef::Bead(bead("b1")), ReviewVerdict::Approved, 2),
    );
    assert!(cmds
        .iter()
        .any(|c| matches!(c, EngineCommand::Git(GitOp::FfMerge { .. }))));
}

#[test]
fn max_review_rounds_escalates_exactly_once() {
    // max_review_rounds = 3: at the cap (bound round = current round = 3), a further
    // ChangesRequested escalates instead of looping.
    let s = in_review_round(seeded(cfg(), LifecyclePhase::Build, &["b1"]), "b1", 3);
    let (_, cmds) = fold(
        &s,
        reviewed(
            EntityRef::Bead(bead("b1")),
            ReviewVerdict::ChangesRequested {
                feedback: "still wrong".into(),
            },
            3,
        ),
    );
    let escalations = cmds
        .iter()
        .filter(|c| {
            matches!(
                c,
                EngineCommand::Domain(CommandKind::Entity(EntityCommand::EmitCondition {
                    kind: ConditionKind::Escalation,
                    ..
                }))
            )
        })
        .count();
    assert_eq!(escalations, 1, "exactly one ESCALATION at the round cap");
    assert!(
        !emits_set_status(&cmds, DomainStatusKind::Building),
        "it does not request another round"
    );
    // The exhausted-round reviewer is consumed too (zero-problematic-state).
    assert!(reaps_run(&cmds, "rev-1"));
}

#[test]
fn goal_review_with_involve_never_advances_on_the_verdict() {
    // Goal review configured + involve=never: all beads Done → enter Review (not straight to
    // Deliver); the reviewer launches (with its kickoff) but NO human gate is withheld; the passing
    // verdict advances directly to Deliver (the deployed `never`-path, now actually exercised live).
    let config = OrchestrationConfig {
        goal_review: Hook::new("review the whole branch for cohesion"),
        involve_in_goal_review: InvolveGate::Never,
        ..cfg()
    };
    let mut s = seeded(config, LifecyclePhase::Build, &["b1"]);
    let (after_done, cmds) = fold(
        &s,
        act(EventKind::BeadStatusSet {
            bead: bead("b1"),
            status: DomainStatus::Done,
        }),
    );
    s = after_done;
    assert!(
        emits_set_goal_phase(&cmds, LifecyclePhase::Review),
        "goal review gates delivery"
    );
    // Entering Review increments the goal round to 1 and launches a goal reviewer with a kickoff
    // (never `None`); with involve=never no GOAL_REVIEW gate/condition is raised.
    let (s2, enter) = fold(
        &s,
        act(EventKind::GoalPhaseSet {
            goal: gid(),
            phase: LifecyclePhase::Review,
        }),
    );
    assert!(launches_reviewer_with_kickoff(&enter));
    assert!(
        !emits_withhold(&enter, GateKind::GoalReview),
        "never → no human gate"
    );
    assert!(!emits_condition(&enter, ConditionKind::GoalReview));
    // A passing goal-review verdict (bound to the authoritative round 1) advances to Deliver.
    let (_, pass) = fold(
        &s2,
        reviewed(EntityRef::Goal(gid()), ReviewVerdict::Approved, 1),
    );
    assert!(emits_set_goal_phase(&pass, LifecyclePhase::Deliver));
}

#[test]
fn goal_review_involve_composes_the_verdict_and_the_human_approval() {
    // Goal review configured + involve=always (the default): entering Review withholds a DURABLE
    // GoalReview gate + GOAL_REVIEW. Deliver waits for BOTH the reviewer verdict AND the human
    // approval — neither alone advances (no double-advance).
    let config = OrchestrationConfig {
        goal_review: Hook::new("review the whole branch for cohesion"),
        ..cfg() // involve_in_goal_review defaults to Always (pauses)
    };
    let s = seeded(config, LifecyclePhase::Build, &["b1"]);
    let s = fold(
        &s,
        act(EventKind::BeadStatusSet {
            bead: bead("b1"),
            status: DomainStatus::Done,
        }),
    )
    .0;
    let (s, enter) = fold(
        &s,
        act(EventKind::GoalPhaseSet {
            goal: gid(),
            phase: LifecyclePhase::Review,
        }),
    );
    assert!(launches_reviewer_with_kickoff(&enter));
    assert!(emits_withhold(&enter, GateKind::GoalReview));
    assert!(
        emits_condition(&enter, ConditionKind::GoalReview),
        "the paired GOAL_REVIEW condition surfaces to the human"
    );
    // Settle the durable gate into the read model (the seam's fold-back).
    let s = settle(s, &pid(), &enter);
    assert_eq!(
        s.orch.gate_withheld(&pid(), &EntityRef::Goal(gid())),
        Some(GateKind::GoalReview)
    );
    // The reviewer's verdict passes (round 1) — but the human gate is still withheld → NO advance.
    let (s, verdict) = fold(
        &s,
        reviewed(EntityRef::Goal(gid()), ReviewVerdict::Approved, 1),
    );
    assert!(
        !emits_set_goal_phase(&verdict, LifecyclePhase::Deliver),
        "the verdict alone does not advance when the human is involved"
    );
    // The human approves → release the gate, resolve GOAL_REVIEW, advance to Deliver (both cleared).
    let (_, approved) = fold(
        &s,
        EngineEvent::Approve {
            on: EntityRef::Goal(gid()),
            plan_version: None,
            now_ms: 0,
        },
    );
    assert!(emits_release(&approved, GateKind::GoalReview));
    assert!(
        approved.iter().any(|c| matches!(
            c,
            EngineCommand::Domain(CommandKind::Entity(EntityCommand::ResolveCondition {
                trigger: orc_protocol::domain::AutoResolveTrigger::GoalReviewApproved,
                ..
            }))
        )),
        "the released gate resolves its paired GOAL_REVIEW condition (no leak)"
    );
    assert!(emits_set_goal_phase(&approved, LifecyclePhase::Deliver));
}

#[test]
fn a_silent_reviewer_surfaces_to_a_human_and_never_auto_approves() {
    // Capture-only / silent reviewer (no structured channel → no verdict): the bead must not hang
    // silently in Reviewing — the deployed Stalled/Dead safety net surfaces it (the respawn-
    // exhausted reviewer arrives here as AgentDead) — and NOTHING fabricates a verdict: no merge,
    // no Done, no feedback. Fail-safe-to-human, never auto-approve.
    let s = in_review_round(seeded(yolo_cfg(), LifecyclePhase::Build, &["b1"]), "b1", 1);
    let (next, cmds) = fold(
        &s,
        EngineEvent::AgentDead {
            run: RunId::new("rev-silent"),
            on: EntityRef::Bead(bead("b1")),
            now_ms: 0,
        },
    );
    assert!(
        emits_condition(&cmds, ConditionKind::Escalation),
        "the silent reviewer's bead is surfaced for a human"
    );
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, EngineCommand::Git(GitOp::FfMerge { .. }))),
        "no fabricated approval"
    );
    assert!(
        !emits_set_status(&cmds, DomainStatusKind::Done),
        "the bead is not silently completed"
    );
    assert_eq!(
        next.orch.bead_status(&bead("b1")),
        Some(DomainStatusKind::Reviewing),
        "the bead's state is honest (still in review, now escalated) — never auto-approved"
    );
}

#[test]
fn goal_review_failure_creates_corrective_beads_and_re_dispatches() {
    let config = OrchestrationConfig {
        goal_review: Hook::new("strict review"),
        ..cfg()
    };
    let s = seeded(config, LifecyclePhase::Review, &["b1"]);
    let (_, fail) = fold(
        &s,
        reviewed(
            EntityRef::Goal(gid()),
            ReviewVerdict::ChangesRequested {
                feedback: "missing error handling".into(),
            },
            0,
        ),
    );
    assert!(fail.iter().any(|c| matches!(
        c,
        EngineCommand::Domain(CommandKind::Entity(EntityCommand::CreateBead { .. }))
    )));
    assert!(emits_set_goal_phase(&fail, LifecyclePhase::Dispatch));
}

// ── §5 — gates, posture, and the non-bypassable hard safety net (exhaustive posture × signal) ─────────

#[test]
fn merge_gate_withholds_under_interactive_and_releases_on_approve() {
    // Interactive + the default merge gate (Ask): an approval withholds the ff-merge as a DURABLE
    // `GateKind::Merge` gate until an explicit Approve releases it (the deployed in-memory bool that
    // was lost on restart is gone).
    let mut s = in_review_round(seeded(cfg(), LifecyclePhase::Build, &["b1"]), "b1", 1);
    let (after, withheld) = fold(
        &s,
        reviewed(EntityRef::Bead(bead("b1")), ReviewVerdict::Approved, 1),
    );
    assert!(
        emits_withhold(&withheld, GateKind::Merge),
        "Interactive withholds the merge as a durable gate"
    );
    assert!(
        !emits_ff_merge(&withheld),
        "Interactive withholds the merge"
    );
    // Settle the durable gate into the read model (the seam's fold-back), then approve.
    s = settle(after, &pid(), &withheld);
    assert_eq!(
        s.orch.gate_withheld(&pid(), &EntityRef::Bead(bead("b1"))),
        Some(GateKind::Merge)
    );
    let (_, approved) = fold(
        &s,
        EngineEvent::Approve {
            on: EntityRef::Bead(bead("b1")),
            plan_version: None,
            now_ms: 0,
        },
    );
    assert!(emits_release(&approved, GateKind::Merge));
    assert!(
        emits_ff_merge(&approved),
        "an explicit Approve releases the gate"
    );
}

#[test]
fn dispatch_gate_withholds_and_releases_on_approve() {
    // Interactive + the default dispatch gate (Ask): a ready bead is WITHHELD (no engineer launch)
    // until an explicit Approve releases it — closing the deployed-but-unimplemented Approve-dispatch
    // requirement (the `ready` path launched unconditionally before M2).
    let s = seeded(cfg(), LifecyclePhase::Dispatch, &["b1"]);
    let (after, withheld) = fold(
        &s,
        EngineEvent::Ready {
            project: pid(),
            beads: vec![bead("b1")],
            now_ms: 0,
        },
    );
    assert!(
        emits_withhold(&withheld, GateKind::Dispatch),
        "the dispatch gate withholds the launch"
    );
    assert_eq!(
        engineer_launches(&withheld),
        0,
        "no engineer launches while the dispatch gate is withheld"
    );
    // Settle the durable gate, then approve → release + provision + launch the engineer.
    let s = settle(after, &pid(), &withheld);
    assert_eq!(
        s.orch.gate_withheld(&pid(), &EntityRef::Bead(bead("b1"))),
        Some(GateKind::Dispatch)
    );
    let (_, approved) = fold(
        &s,
        EngineEvent::Approve {
            on: EntityRef::Bead(bead("b1")),
            plan_version: None,
            now_ms: 0,
        },
    );
    assert!(emits_release(&approved, GateKind::Dispatch));
    assert_eq!(
        engineer_launches(&approved),
        1,
        "the released dispatch gate launches the engineer"
    );
    assert!(
        approved
            .iter()
            .any(|c| matches!(c, EngineCommand::Git(GitOp::CreateBeadWorktree { .. }))),
        "the bead is provisioned before the launch"
    );
}

#[test]
fn a_stale_goal_tier_verdict_is_dropped_at_its_bound_round() {
    // The goal-tier verdict is round-bound (M2 binds `(Reviewer, Goal)` → the authoritative goal
    // round): a verdict for a superseded round is dropped, exactly like the bead tier.
    let config = OrchestrationConfig {
        goal_review: Hook::new("review"),
        involve_in_goal_review: InvolveGate::Never,
        ..cfg()
    };
    let s = seeded(config, LifecyclePhase::Build, &["b1"]);
    // Enter Review → goal round becomes 1.
    let s = fold(
        &s,
        act(EventKind::GoalPhaseSet {
            goal: gid(),
            phase: LifecyclePhase::Review,
        }),
    )
    .0;
    // A verdict bound to round 0 (a superseded reviewer) is dropped — no advance.
    let (_, stale) = fold(
        &s,
        reviewed(EntityRef::Goal(gid()), ReviewVerdict::Approved, 0),
    );
    assert!(
        !emits_set_goal_phase(&stale, LifecyclePhase::Deliver),
        "a stale-round goal verdict is dropped"
    );
    // The current-round verdict (1) advances.
    let (_, fresh) = fold(
        &s,
        reviewed(EntityRef::Goal(gid()), ReviewVerdict::Approved, 1),
    );
    assert!(emits_set_goal_phase(&fresh, LifecyclePhase::Deliver));
}

/// The hard safety net is the single chokepoint: **every** posture × **every** escalation-class signal
/// surfaces its condition. YOLO never suppresses it.
#[test]
fn the_safety_net_escalates_under_every_posture_and_signal() {
    let postures = [("interactive", cfg()), ("yolo", yolo_cfg())];
    for (label, config) in postures {
        // Blocked → BLOCKED.
        let s = seeded(config.clone(), LifecyclePhase::Build, &["b1"]);
        let (_, c) = fold(
            &s,
            worker_on_bead("b1", WorkerSignal::Blocked { reason: "x".into() }),
        );
        assert!(
            emits_condition(&c, ConditionKind::Blocked),
            "{label}: blocked"
        );

        // Question → QUESTION.
        let (_, c) = fold(
            &s,
            worker_on_bead("b1", WorkerSignal::Question { text: "x".into() }),
        );
        assert!(
            emits_condition(&c, ConditionKind::Question),
            "{label}: question"
        );

        // Out-of-scope → ESCALATION (+ a bead).
        let (_, c) = fold(
            &s,
            worker_on_bead(
                "b1",
                WorkerSignal::Found {
                    kind: FoundKind::OutOfScope,
                    detail: "x".into(),
                },
            ),
        );
        assert!(
            emits_condition(&c, ConditionKind::Escalation),
            "{label}: out-of-scope"
        );

        // Max review rounds → ESCALATION (the bead actually at the capped round).
        let s3 = in_review_round(s.clone(), "b1", 3);
        let (_, c) = fold(
            &s3,
            reviewed(
                EntityRef::Bead(bead("b1")),
                ReviewVerdict::ChangesRequested {
                    feedback: "x".into(),
                },
                3,
            ),
        );
        assert!(
            emits_condition(&c, ConditionKind::Escalation),
            "{label}: max-rounds"
        );

        // Dead worker → ESCALATION (worktree preserved: no Reap/teardown emitted).
        let (_, c) = fold(
            &s,
            EngineEvent::AgentDead {
                run: RunId::new("run-b1"),
                on: EntityRef::Bead(bead("b1")),
                now_ms: 0,
            },
        );
        assert!(
            emits_condition(&c, ConditionKind::Escalation),
            "{label}: dead"
        );
        assert!(
            !c.iter().any(|x| matches!(x, EngineCommand::Reap { .. })),
            "{label}: Dead is never auto-torn-down"
        );

        // Budget cap (3c seam) → ESCALATION through the SAME chokepoint.
        let (_, c) = fold(
            &s,
            EngineEvent::BudgetExceeded {
                project: pid(),
                on: EntityRef::Bead(bead("b1")),
                now_ms: 0,
            },
        );
        assert!(
            emits_condition(&c, ConditionKind::Escalation),
            "{label}: budget"
        );

        // Unsettled conflict → ESCALATION: a resolver that reports Blocked while resolving.
        let mut sc = in_review_round(
            seeded(config.clone(), LifecyclePhase::Build, &["b2"]),
            "b2",
            1,
        );
        sc = fold(
            &sc,
            reviewed(EntityRef::Bead(bead("b2")), ReviewVerdict::Approved, 1),
        )
        .0; // (auto-merge only under yolo; under interactive the bead is approved-pending)
        sc = fold(
            &sc,
            EngineEvent::Merge {
                bead: bead("b2"),
                outcome: MergeAttempt::Diverged { conflict: true },
                now_ms: 0,
            },
        )
        .0; // spawns the resolver, marks resolving
        let (_, c) = fold(
            &sc,
            worker_on_bead(
                "b2",
                WorkerSignal::Blocked {
                    reason: "cannot settle".into(),
                },
            ),
        );
        assert!(
            emits_condition(&c, ConditionKind::Escalation),
            "{label}: unsettled conflict"
        );
    }
}

// ── §6 — conflict-resolver + rebase ───────────────────────────────────────────────────────────────────

#[test]
fn a_clean_divergence_rebases_then_a_conflict_spawns_the_resolver() {
    let s = seeded(cfg(), LifecyclePhase::Build, &["b1"]);
    // Clean divergence → rebase (the engine's decision), no resolver agent.
    let (_, clean) = fold(
        &s,
        EngineEvent::Merge {
            bead: bead("b1"),
            outcome: MergeAttempt::Diverged { conflict: false },
            now_ms: 0,
        },
    );
    assert!(clean
        .iter()
        .any(|c| matches!(c, EngineCommand::Git(GitOp::Rebase { .. }))));
    assert!(!emits_launch(&clean, AgentRole::ConflictResolver));

    // True conflict → spawn the conflict-resolver agent.
    let (_, conflict) = fold(
        &s,
        EngineEvent::Merge {
            bead: bead("b1"),
            outcome: MergeAttempt::Diverged { conflict: true },
            now_ms: 0,
        },
    );
    assert!(emits_launch(&conflict, AgentRole::ConflictResolver));
}

#[test]
fn a_settled_conflict_retries_the_ff_merge() {
    let mut s = seeded(cfg(), LifecyclePhase::Build, &["b1"]);
    s = fold(
        &s,
        EngineEvent::Merge {
            bead: bead("b1"),
            outcome: MergeAttempt::Diverged { conflict: true },
            now_ms: 0,
        },
    )
    .0; // resolver spawned, bead resolving
        // The resolver settles (Completed) → retry the ff-merge.
    let (_, settled) = fold(&s, worker_on_bead("b1", WorkerSignal::Completed));
    assert!(settled
        .iter()
        .any(|c| matches!(c, EngineCommand::Git(GitOp::FfMerge { .. }))));
}

#[test]
fn a_successful_merge_marks_the_bead_done_and_waves() {
    let s = seeded(cfg(), LifecyclePhase::Build, &["b1"]);
    let (_, cmds) = fold(
        &s,
        EngineEvent::Merge {
            bead: bead("b1"),
            outcome: MergeAttempt::Merged,
            now_ms: 0,
        },
    );
    assert!(emits_set_status(&cmds, DomainStatusKind::Done));
}

// ── §7 — delivery (configured vs manual; never merge to main; GOAL_COMPLETE) ──────────────────────────

#[test]
fn manual_delivery_presents_the_branch_and_never_merges_to_main() {
    // Empty delivery hook → manual presentation (DELIVERY); no merge-to-main command exists at all.
    let s = seeded(cfg(), LifecyclePhase::Deliver, &[]);
    let (_, cmds) = fold(
        &s,
        act(EventKind::GoalPhaseSet {
            goal: gid(),
            phase: LifecyclePhase::Deliver,
        }),
    );
    assert!(emits_condition(&cmds, ConditionKind::Delivery));
    // There is no "merge to main" command in the engine vocabulary — main is structurally untouched.
}

#[test]
fn configured_delivery_with_opt_out_completes_directly() {
    let config = OrchestrationConfig {
        delivery: Hook::new("push and open a PR"),
        involve_in_delivery: InvolveGate::Never,
        ..cfg()
    };
    let s = seeded(config, LifecyclePhase::Deliver, &[]);
    let (_, cmds) = fold(
        &s,
        act(EventKind::GoalPhaseSet {
            goal: gid(),
            phase: LifecyclePhase::Deliver,
        }),
    );
    assert!(
        emits_condition(&cmds, ConditionKind::GoalComplete),
        "completes directly"
    );
}

// ── §2 — configurable phases-as-data (default rail actions + a custom rail with no engine change) ─────

#[test]
fn investigate_launches_a_scout_from_phase_data() {
    let s = seeded(cfg(), LifecyclePhase::Build, &[]);
    let (_, cmds) = fold(
        &s,
        act(EventKind::GoalPhaseSet {
            goal: gid(),
            phase: LifecyclePhase::Investigate,
        }),
    );
    assert!(emits_launch(&cmds, AgentRole::Scout));
}

#[test]
fn entering_plan_launches_the_board_not_a_plan_review_condition() {
    // 3b direct cutover: entering Plan launches the co-planning **board roster** (as phase data, no
    // `if phase == Plan` branch) — it does NOT raise PLAN_REVIEW on bare entry (the deployed
    // condition-only Plan path is deleted; PLAN_REVIEW now surfaces at the *present*).
    let s = seeded(cfg(), LifecyclePhase::Build, &[]);
    let (_, cmds) = fold(
        &s,
        act(EventKind::GoalPhaseSet {
            goal: gid(),
            phase: LifecyclePhase::Plan,
        }),
    );
    assert!(emits_launch_roster(&cmds), "the board roster launches");
    assert!(
        !emits_condition(&cmds, ConditionKind::PlanReview),
        "no PLAN_REVIEW on bare Plan entry — it surfaces at the present"
    );
}

#[test]
fn a_synthesized_plan_presents_a_durable_plan_gate_unless_opted_out() {
    // Involve-on (default Always): the present writes the artifact, reaps the board, and withholds a
    // durable GateKind::Plan (surfacing PLAN_REVIEW) — only Approve releases it.
    let s = seeded(cfg(), LifecyclePhase::Plan, &[]);
    let (_, cmds) = fold(&s, plan_synth(plan_v(&[("a", &[])])));
    assert!(emits_plan_artifact(&cmds), "the artifact is written");
    assert!(emits_reap_board(&cmds), "the deliberated board is reaped");
    assert!(
        emits_withhold(&cmds, GateKind::Plan),
        "the durable Plan gate is withheld"
    );
    assert!(
        emits_condition(&cmds, ConditionKind::PlanReview),
        "the paired PLAN_REVIEW surfaces"
    );
    assert!(!emits_decompose(&cmds), "no decomposition before approval");

    // Involve-off (YOLO): the present proceeds straight to decomposition + Dispatch, no withhold.
    let yolo = OrchestrationConfig {
        involve_in_plan: InvolveGate::Never,
        ..cfg()
    };
    let s2 = seeded(yolo, LifecyclePhase::Plan, &[]);
    let (_, cmds2) = fold(&s2, plan_synth(plan_v(&[("a", &[])])));
    assert!(
        !emits_withhold(&cmds2, GateKind::Plan),
        "no withhold under YOLO"
    );
    assert!(emits_decompose(&cmds2), "YOLO decomposes the plan directly");
    assert!(emits_set_goal_phase(&cmds2, LifecyclePhase::Dispatch));
}

#[test]
fn a_stale_plan_approval_is_rejected_a_current_one_decomposes() {
    // Present version 1 (involve-on → withheld Plan gate), settle the durable gate.
    let s = seeded(cfg(), LifecyclePhase::Plan, &[]);
    let (after, present) = fold(&s, plan_synth(plan_v(&[("a", &[]), ("b", &["a"])])));
    let s = settle(after, &pid(), &present);
    assert_eq!(
        s.orch.gate_withheld(&pid(), &EntityRef::Goal(gid())),
        Some(GateKind::Plan)
    );

    // A stale-version Approve (naming v0) is rejected — the gate stays withheld, nothing decomposes.
    let (_, stale) = fold(
        &s,
        EngineEvent::Approve {
            on: EntityRef::Goal(gid()),
            plan_version: Some(0),
            now_ms: 0,
        },
    );
    assert!(stale.is_empty(), "a stale plan approval emits nothing");

    // The current-version Approve releases the gate (resolving PLAN_REVIEW) + decomposes + Dispatch.
    let (_, approved) = fold(
        &s,
        EngineEvent::Approve {
            on: EntityRef::Goal(gid()),
            plan_version: Some(1),
            now_ms: 0,
        },
    );
    assert!(emits_release(&approved, GateKind::Plan));
    assert!(
        emits_decompose(&approved),
        "the approved version decomposes"
    );
    assert!(emits_set_goal_phase(&approved, LifecyclePhase::Dispatch));
}

#[test]
fn plan_feedback_respins_to_a_new_version_without_releasing_the_gate() {
    let s = seeded(cfg(), LifecyclePhase::Plan, &[]);
    let (after, present) = fold(&s, plan_synth(plan_v(&[("a", &[])])));
    let s = settle(after, &pid(), &present);
    // A direct plan edit re-spins to a NEW version (artifact re-emitted) and does NOT release the gate.
    let (after_edit, edited) = fold(
        &s,
        EngineEvent::PlanEdited {
            goal: gid(),
            plan: plan_v(&[("a", &[]), ("c", &[])]),
            now_ms: 0,
        },
    );
    assert!(emits_plan_artifact(&edited), "the new version re-renders");
    assert!(
        !emits_release(&edited, GateKind::Plan),
        "feedback never releases the Plan gate"
    );
    // The version advanced to 2 (still withheld) — so the old Approve{1} is now stale (rejected).
    let (_, stale) = fold(
        &after_edit,
        EngineEvent::Approve {
            on: EntityRef::Goal(gid()),
            plan_version: Some(1),
            now_ms: 0,
        },
    );
    assert!(stale.is_empty(), "the superseded version is rejected");
}

#[test]
fn an_open_budget_escalation_circuit_breaks_dispatch_until_cleared() {
    // 3c — the budget circuit-breaker (the deployed no-op fix). YOLO so a ready bead would otherwise
    // launch immediately; the open budget Escalation must pause it.
    let s = seeded(yolo_cfg(), LifecyclePhase::Dispatch, &["b1"]);
    let (s, _) = fold(
        &s,
        act(EventKind::ConditionEmitted {
            condition: ConditionId::new("c-budget"),
            kind: ConditionKind::Escalation,
            on: EntityRef::Project(pid()),
            detail: Some("budget cap exceeded".into()),
            cause: Some(ConditionCause::Budget),
        }),
    );
    let (_, blocked) = fold(
        &s,
        EngineEvent::Ready {
            project: pid(),
            beads: vec![bead("b1")],
            now_ms: 0,
        },
    );
    assert_eq!(
        engineer_launches(&blocked),
        0,
        "an open budget escalation circuit-breaks new dispatch for the scope"
    );

    // The AUTONOMOUS un-pause: cost emits BudgetCleared → the fold resolves the escalation via
    // EscalationHandled (NEVER a human Approve).
    let (_, cleared) = fold(
        &s,
        EngineEvent::BudgetCleared {
            project: pid(),
            on: EntityRef::Project(pid()),
            now_ms: 0,
        },
    );
    assert!(
        cleared.iter().any(|c| matches!(
            c,
            EngineCommand::Domain(CommandKind::Entity(EntityCommand::ResolveCondition {
                trigger: AutoResolveTrigger::EscalationHandled,
                ..
            }))
        )),
        "the un-pause resolves via EscalationHandled, autonomously"
    );
    // Feed the resolution back → the circuit-breaker lifts → dispatch resumes under the cap.
    let s2 = settle(s, &pid(), &cleared);
    let (_, resumed) = fold(
        &s2,
        EngineEvent::Ready {
            project: pid(),
            beads: vec![bead("b1")],
            now_ms: 0,
        },
    );
    assert_eq!(
        engineer_launches(&resumed),
        1,
        "the autonomous clear resumes dispatch"
    );
}

#[test]
fn board_members_count_against_the_unified_cap_and_a_dead_member_is_excluded() {
    // YOLO so a freed slot actually launches an engineer (the dispatch gate doesn't withhold).
    let cap2 = OrchestrationConfig {
        max_workers: 2,
        ..yolo_cfg()
    };
    let s = seeded(cap2, LifecyclePhase::Plan, &["b1"]);
    // Two board members launched → the unified active count is 2 (= the cap).
    let (s, _) = fold(
        &s,
        EngineEvent::BoardLaunched {
            goal: gid(),
            count: 2,
            now_ms: 0,
        },
    );
    // A ready bead cannot dispatch — the live board fills the cap (Capacity, no engineer launch).
    let (_, throttled) = fold(
        &s,
        EngineEvent::Ready {
            project: pid(),
            beads: vec![bead("b1")],
            now_ms: 0,
        },
    );
    assert_eq!(
        engineer_launches(&throttled),
        0,
        "the live board fills the worker cap"
    );
    assert!(emits_condition(&throttled, ConditionKind::Capacity));

    // A board member dying is EXCLUDED (a cap decrement), never escalated.
    let (s, ended) = fold(
        &s,
        EngineEvent::BoardMemberEnded {
            goal: gid(),
            now_ms: 0,
        },
    );
    assert!(
        ended.is_empty(),
        "a dead board member emits nothing — no escalation"
    );
    // With a slot freed, the ready bead now dispatches an engineer.
    let (_, dispatched) = fold(
        &s,
        EngineEvent::Ready {
            project: pid(),
            beads: vec![bead("b1")],
            now_ms: 0,
        },
    );
    assert_eq!(
        engineer_launches(&dispatched),
        1,
        "the freed slot admits the engineer"
    );
}

#[test]
fn a_per_goal_involve_override_beats_the_project_default() {
    // The project default is involve-in-plan = Always (pause); the goal opts OUT explicitly —
    // the per-goal carrier (GoalCreated.involve) beats the config default at the Plan moment.
    let mut orch = OrchestrationState::default();
    orch.configure(pid(), cfg()); // involve_in_plan: Always
    let mut state = EngineState::new(FleetState::default(), orch);
    state = fold(
        &state,
        act(EventKind::GoalCreated {
            goal: gid(),
            project: pid(),
            name: "g".into(),
            branch: "goal/g".into(),
            phase: LifecyclePhase::Build,
            involve: orc_protocol::domain::InvolveOverrides {
                plan: Some(orc_protocol::domain::InvolveChoice::Never),
                goal_review: None,
                delivery: None,
            },
            planning_seed: None,
        }),
    )
    .0;
    let (_, cmds) = fold(
        &state,
        act(EventKind::GoalPhaseSet {
            goal: gid(),
            phase: LifecyclePhase::Plan,
        }),
    );
    assert!(
        !emits_condition(&cmds, ConditionKind::PlanReview),
        "the goal's explicit Never beats the project's Always"
    );
    // An absent override falls through to the project default (the deployed behavior, unchanged) —
    // proven by `the_plan_involve_gate_raises_plan_review_unless_opted_out` above.
}

#[test]
fn a_custom_rail_is_driven_with_no_engine_change() {
    // A rail that omits/reorders phases is driven purely by the phase descriptors: a goal created
    // straight in Dispatch (skipping Investigate/Plan/Decompose) still dispatches generically.
    let s = seeded(cfg(), LifecyclePhase::Build, &[]);
    let (_, cmds) = fold(
        &s,
        act(EventKind::GoalPhaseSet {
            goal: gid(),
            phase: LifecyclePhase::Dispatch,
        }),
    );
    assert!(cmds
        .iter()
        .any(|c| matches!(c, EngineCommand::EvaluateReady { .. })));
}

// ── §4.3 — the answer down-channel closes a Question/Blocked ──────────────────────────────────────────

#[test]
fn an_answer_resumes_a_questioning_worker() {
    let mut s = seeded(cfg(), LifecyclePhase::Build, &["b1"]);
    // The bead is in Question.
    s = fold(
        &s,
        act(EventKind::BeadStatusSet {
            bead: bead("b1"),
            status: DomainStatus::Question,
        }),
    )
    .0;
    let (_, cmds) = fold(
        &s,
        EngineEvent::Resume {
            run: RunId::new("eng-1"),
            on: EntityRef::Bead(bead("b1")),
            text: "use postgres".into(),
            now_ms: 0,
        },
    );
    // Delivered + resolved + resumed (the loop closes).
    assert!(cmds.iter().any(|c| matches!(
        c,
        EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::SendPrompt { text, .. })) if text.contains("use postgres")
    )));
    assert!(cmds.iter().any(|c| matches!(
        c,
        EngineCommand::Domain(CommandKind::Entity(EntityCommand::ResolveCondition { .. }))
    )));
    assert!(emits_set_status(&cmds, DomainStatusKind::Building));
}

// ── §8 — control plane: NL hooks are ROUTED to the agent verbatim (never parsed) ──────────────────────

#[test]
fn nl_hooks_reach_the_engineer_verbatim_in_the_brief() {
    // The worktree-setup + assignment hooks are opaque NL strings; the engine composes them into the
    // brief delivered on dispatch and never interprets their semantics.
    let config = OrchestrationConfig {
        worktree_setup: Hook::new("pnpm install && cp .env.example .env"),
        assignment_brief: Hook::new("follow the repo's commit conventions"),
        ..cfg()
    };
    let s = seeded(config, LifecyclePhase::Build, &["b1"]);
    let (_, cmds) = fold(
        &s,
        act(EventKind::BeadAssigned {
            bead: bead("b1"),
            run: Some(RunId::new("eng-1")),
        }),
    );
    let brief = cmds.iter().find_map(|c| match c {
        EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::SendPrompt {
            run,
            text,
        })) if run.as_str() == "eng-1" => Some(text.clone()),
        _ => None,
    });
    let brief = brief.expect("a brief is delivered to the assigned engineer");
    // Both hooks appear verbatim — the engine only chose the moment + recipient, it did not parse them.
    assert!(brief.contains("pnpm install && cp .env.example .env"));
    assert!(brief.contains("follow the repo's commit conventions"));
    // The brief composes the bead's FULL spec with the goal context (§5 of the live execution path):
    // title + description + acceptance criteria, never title-only.
    assert!(brief.contains("Goal: g"));
    assert!(brief.contains("bead b1"));
    assert!(brief.contains("description of b1"));
    assert!(brief.contains("acceptance for b1"));
}
