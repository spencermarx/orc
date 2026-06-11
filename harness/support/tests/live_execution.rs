//! The **live execution path** between the fold and the real world (§1 of
//! `complete-live-execution-path`): a fold-dispatched bead actually spawns a fully-supervised
//! engineer through the ONE launch path (the deployed FATAL silent drop, closed), fold-emitted
//! `SendPrompt` delivers, and the human's `Approve`/`ProvideAnswer` wire commands produce
//! `EngineEvent::Approve`/`Resume` (Interactive posture is releasable over the wire).
//!
//! Real collaborators end to end: real tmux on a private socket, the real `fake-agent` binary,
//! real SQLite, the real WS server. No sleeps — deadline-bounded waits only.

use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

use orc_api::{serve, RunningServer, ServeConfig};
use orc_engine::OrchestrationConfig;
use orc_harness::{fake_agent_bin, wait_until, GitFixture, TmuxFixture};
use orc_protocol::domain::{
    AgentCommand, AgentRole, AutonomyPosture, BeadId, CommandKind, ConditionKind, DomainStatusKind,
    EntityCommand, EntityRef, EventKind, GoalId, Harness, IdempotencyKey, LifecyclePhase,
    ProjectId, WorkspaceId,
};
use orc_protocol::wire::{
    ClientMessage, Command, CommandOutcome, Query, QueryKind, QueryResultKind, ServerMessage,
    Subscribe, Topic,
};
use orc_store::{Db, SYSTEM_WORKSPACE_ID};

type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

const DEADLINE: Duration = Duration::from_secs(20);

async fn send(ws: &mut WsStream, msg: ClientMessage) {
    ws.send(Message::Text(serde_json::to_string(&msg).unwrap()))
        .await
        .unwrap();
}

/// Read the next decodable `ServerMessage`, honoring a deadline.
async fn recv(ws: &mut WsStream, timeout: Duration) -> Option<ServerMessage> {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.checked_duration_since(Instant::now())?;
        match tokio::time::timeout(remaining, ws.next()).await {
            Ok(Some(Ok(Message::Text(t)))) => {
                if let Ok(m) = serde_json::from_str::<ServerMessage>(&t) {
                    return Some(m);
                }
            }
            Ok(Some(Ok(_))) => continue,
            _ => return None,
        }
    }
}

/// Send a command and await its correlated result.
async fn command(ws: &mut WsStream, id: &str, kind: CommandKind) -> CommandOutcome {
    send(
        ws,
        ClientMessage::Command(Command {
            id: id.into(),
            idempotency_key: IdempotencyKey::new(format!("key-{id}")),
            kind,
        }),
    )
    .await;
    let deadline = Instant::now() + DEADLINE;
    while let Some(msg) = recv(ws, deadline.saturating_duration_since(Instant::now())).await {
        if let ServerMessage::CommandResult(r) = msg {
            if r.id == id {
                return r.outcome;
            }
        }
    }
    panic!("no CommandResult for {id}");
}

/// Await the first Fleet delta whose event satisfies `pick`, returning its mapped value.
async fn await_delta<T>(ws: &mut WsStream, mut pick: impl FnMut(&EventKind) -> Option<T>) -> T {
    let deadline = Instant::now() + DEADLINE;
    while let Some(msg) = recv(ws, deadline.saturating_duration_since(Instant::now())).await {
        if let ServerMessage::Delta(d) = msg {
            if let Some(v) = pick(&d.event) {
                return v;
            }
        }
    }
    panic!("expected delta did not arrive");
}

/// Boot a daemon over a tmux fixture with the fake harness as the orchestration default and a
/// personas dir carrying a deterministic engineer persona (role-resolved, injected additively).
async fn boot(fx: &TmuxFixture, dir: &std::path::Path) -> RunningServer {
    boot_with(
        fx,
        dir,
        OrchestrationConfig {
            harness: Harness::Fake,
            ..OrchestrationConfig::default()
        },
        false,
    )
    .await
}

/// As [`boot`], with the orchestration base template + the structured-transcript channel toggled
/// (the worker-signal substrate — enabled for the tests that drive `WorkerSignal`s).
async fn boot_with(
    fx: &TmuxFixture,
    dir: &std::path::Path,
    orch_base: OrchestrationConfig,
    transcripts: bool,
) -> RunningServer {
    let personas = dir.join("personas");
    std::fs::create_dir_all(&personas).unwrap();
    std::fs::write(
        personas.join("engineer.md"),
        "You are TEST-PERSONA, the Orc engineer.\n",
    )
    .unwrap();
    let host = orcd::TmuxAgentHost::new(fx.server().clone(), fake_agent_bin())
        .with_personas_dir(Some(personas))
        .with_transcripts_dir(transcripts.then(|| dir.join("transcripts")));
    serve(
        ServeConfig {
            token: "test-token".into(),
            db: Db::open(&dir.join("orc.sqlite")).unwrap(),
            version: "test".into(),
            // The composition root's seam: fold-emitted launches use the fake harness here.
            orch_base,
        },
        host,
        0,
    )
    .await
    .unwrap()
}

async fn connect(server: &RunningServer) -> WsStream {
    let (mut ws, _) = tokio_tungstenite::connect_async(server.ws_url("test-token"))
        .await
        .unwrap();
    send(
        &mut ws,
        ClientMessage::Subscribe(Subscribe {
            topic: Topic::Fleet,
            from: None,
        }),
    )
    .await;
    ws
}

/// Create project → goal → bead over the wire (the project orchestrating a REAL git repo),
/// returning their minted ids.
async fn create_hierarchy(
    ws: &mut WsStream,
    autonomy: AutonomyPosture,
    repo: &std::path::Path,
    worktree_root: &std::path::Path,
) -> (ProjectId, GoalId, BeadId) {
    let outcome = command(
        ws,
        "create-project",
        CommandKind::Entity(EntityCommand::CreateProject {
            workspace: WorkspaceId::new(SYSTEM_WORKSPACE_ID),
            name: "live".into(),
            autonomy,
            repo_path: repo.to_string_lossy().into_owned(),
            worktree_root: worktree_root.to_string_lossy().into_owned(),
            default_branch: None,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    let project = await_delta(ws, |e| match e {
        EventKind::ProjectCreated { project, .. } => Some(project.clone()),
        _ => None,
    })
    .await;

    let outcome = command(
        ws,
        "create-goal",
        CommandKind::Entity(EntityCommand::CreateGoal {
            project: project.clone(),
            name: "g".into(),
            branch: "orc/goal/g".into(),
            phase: LifecyclePhase::Build,
            involve: Default::default(),
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    let goal = await_delta(ws, |e| match e {
        EventKind::GoalCreated { goal, .. } => Some(goal.clone()),
        _ => None,
    })
    .await;

    let outcome = command(
        ws,
        "create-bead",
        CommandKind::Entity(EntityCommand::CreateBead {
            project: project.clone(),
            goal: goal.clone(),
            title: "wire it up".into(),
            description: "wire the live path end to end".into(),
            acceptance_criteria: "the engineer spawns and works".into(),
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    let bead = await_delta(ws, |e| match e {
        EventKind::BeadCreated { bead, .. } => Some(bead.clone()),
        _ => None,
    })
    .await;

    (project, goal, bead)
}

/// The worker script most tests use: the fake-agent draws its ready prompt, consumes the pasted
/// brief (a real CLI awaits input — the write path's affirmative readiness gate keys on the drawn
/// prompt), confirms it, then awaits the down-channel answer.
const WORKER_SCRIPT: &str = r#"[
    {"step":"await_keys","pattern":"Assignment"},
    {"step":"output","text":"BRIEF-RECEIVED"},
    {"step":"await_keys","pattern":"postgres"},
    {"step":"output","text":"ANSWER-RECEIVED"},
    {"step":"idle"}
]"#;

/// An engineer that works its brief then signals **NeedsReview** over the structured channel —
/// the M1 worker shape (an ephemeral reviewer spawned with the same script parks at its prompt).
const NEEDS_REVIEW_SCRIPT: &str = r#"[
    {"step":"await_keys","pattern":"Assignment"},
    {"step":"output","text":"BRIEF-RECEIVED"},
    {"step":"signal","signal":{"type":"worker_signal","signal":"Working"}},
    {"step":"output","text":"work landed"},
    {"step":"signal","signal":{"type":"worker_signal","signal":"NeedsReview"}},
    {"step":"idle"}
]"#;

/// Script every fake-agent the NEXT-booted daemon's tmux server spawns. The tmux server snapshots
/// its environment at server start (during the daemon's boot reconcile), so the returned guard must
/// be held until `boot` returns — it serializes the env window across parallel tests in this binary
/// (an async-aware mutex: the guard deliberately spans the boot await).
async fn set_script(name: &str, script: &str) -> tokio::sync::MutexGuard<'static, ()> {
    set_scripts(name, script, None).await.0
}

/// As [`set_script`], optionally also scripting the **reviewer role** (`ORC_FAKE_SCRIPT_REVIEWER` —
/// fake-agent resolves its script per `--role`). Returns the reviewer script's path so a test can
/// rewrite its CONTENT between rounds (the env snapshot freezes the path, not the file). The
/// role-scoped var is removed when unused so it can never leak into a sibling test's boot window.
async fn set_scripts(
    name: &str,
    script: &str,
    reviewer: Option<&str>,
) -> (tokio::sync::MutexGuard<'static, ()>, std::path::PathBuf) {
    static ENV: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let guard = ENV.lock().await;
    let path = std::env::temp_dir().join(format!("orc-live-{}-{name}.json", std::process::id()));
    std::fs::write(&path, script).unwrap();
    std::env::set_var("ORC_FAKE_SCRIPT", &path);
    let reviewer_path = std::env::temp_dir().join(format!(
        "orc-live-{}-{name}-reviewer.json",
        std::process::id()
    ));
    match reviewer {
        Some(script) => {
            std::fs::write(&reviewer_path, script).unwrap();
            std::env::set_var("ORC_FAKE_SCRIPT_REVIEWER", &reviewer_path);
        }
        None => std::env::remove_var("ORC_FAKE_SCRIPT_REVIEWER"),
    }
    (guard, reviewer_path)
}

/// Commit a real piece of work in a bead's provisioned worktree (what an engineer's labor leaves
/// behind), so a later ff-merge moves the goal branch for real.
fn commit_work(worktree: &str, file: &str) {
    let run = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(worktree)
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    std::fs::write(std::path::Path::new(worktree).join(file), "the work\n").unwrap();
    run(&["add", "."]);
    run(&[
        "-c",
        "user.email=eng@orc",
        "-c",
        "user.name=eng",
        "commit",
        "-q",
        "-m",
        "feat: the bead's work",
    ]);
}

/// A goal's first bead's recorded provision (branch + worktree), via the served read model.
async fn bead_provision(
    ws: &mut WsStream,
    goal: &GoalId,
    bead: &BeadId,
) -> orc_protocol::domain::BeadProvision {
    send(
        ws,
        ClientMessage::Query(Query {
            id: "q-provision".into(),
            kind: QueryKind::Beads { goal: goal.clone() },
        }),
    )
    .await;
    loop {
        match recv(ws, DEADLINE).await.expect("beads result") {
            ServerMessage::QueryResult(r) if r.id == "q-provision" => match r.kind {
                QueryResultKind::Beads { beads } => {
                    return beads
                        .into_iter()
                        .find(|b| b.id == *bead)
                        .unwrap()
                        .provision
                        .expect("provision recorded at dispatch");
                }
                other => panic!("expected beads, got {other:?}"),
            },
            _ => continue,
        }
    }
}

/// The pane content of the (single) agent pane on the fixture's tmux server.
fn pane_contains(fx: &TmuxFixture, needle: &str) -> bool {
    fx.server()
        .agent_panes()
        .ok()
        .map(|panes| {
            panes.iter().any(|p| {
                fx.server()
                    .capture_pane(&p.pane_id)
                    .map(|c| c.contains(needle))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// **The FATAL gap is closed**: a fold-dispatched ready bead spawns a real, fully-supervised
/// engineer through the one launch path (spawn + health-fold + binding + supervision), is assigned
/// the bead, and receives the fold-composed brief via the fold-emitted `SendPrompt`.
#[tokio::test]
async fn a_fold_dispatched_bead_spawns_a_supervised_engineer_via_the_one_path() {
    let script = set_script("dispatch", WORKER_SCRIPT).await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot(&fx, dir.path()).await;
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    let (project, goal, bead) =
        create_hierarchy(&mut ws, AutonomyPosture::Yolo, repo.path(), &worktrees).await;

    // Creating the goal provisioned its branch off the default branch — on the REAL repo.
    let goal_tip = repo.git(&["rev-parse", "orc/goal/g"]).unwrap();
    let main_tip = repo.git(&["rev-parse", "main"]).unwrap();
    assert_eq!(goal_tip.stdout, main_tip.stdout, "goal branch off main");

    // Entering Dispatch evaluates `ready` and the fold emits AgentControl(Launch) for the bead —
    // previously silently dropped by the store seam; now THE client launch path.
    let outcome = command(
        &mut ws,
        "dispatch",
        CommandKind::Entity(EntityCommand::SetGoalPhase {
            project: project.clone(),
            goal: goal.clone(),
            phase: LifecyclePhase::Dispatch,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);

    // The spawn is persisted + broadcast (run→entity binding atomically at spawn)…
    let run = await_delta(&mut ws, |e| match e {
        EventKind::AgentSpawned { run, role, harness } => {
            assert_eq!(*role, AgentRole::Engineer);
            assert_eq!(*harness, Harness::Fake);
            Some(run.clone())
        }
        _ => None,
    })
    .await;
    // …the engineer is assigned its bead (the run→work binding the brief rides on)…
    let assigned_run = await_delta(&mut ws, |e| match e {
        EventKind::BeadAssigned {
            bead: b,
            run: Some(r),
        } if *b == bead => Some(r.clone()),
        _ => None,
    })
    .await;
    assert_eq!(assigned_run, run);
    // …and moves to Building (the dispatch-confirmed transition).
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            assert_eq!(*status, DomainStatusKind::Building);
            Some(())
        }
        _ => None,
    })
    .await;

    // The engineer is REAL: a live pane on the private tmux server, identity-stamped with the run.
    assert!(
        wait_until(
            || {
                fx.server()
                    .agent_panes()
                    .map(|panes| {
                        panes
                            .iter()
                            .any(|p| p.run_id.as_deref() == Some(run.as_str()) && !p.dead)
                    })
                    .unwrap_or(false)
            },
            DEADLINE,
        ),
        "the fold-dispatched engineer must be a live tmux pane"
    );

    // It is SUPERVISED from birth: its terminal output streams on its AgentStream topic.
    send(
        &mut ws,
        ClientMessage::Subscribe(Subscribe {
            topic: Topic::AgentStream { run: run.clone() },
            from: None,
        }),
    )
    .await;
    let streamed = await_delta(&mut ws, |e| match e {
        EventKind::AgentOutput { run: r, .. } if *r == run => Some(()),
        _ => None,
    })
    .await;
    let () = streamed;

    // The bead's worktree was provisioned off the goal branch and RECORDED on the row — and the
    // engineer runs IN the recorded worktree (its cwd; the record, never the rule, is read).
    send(
        &mut ws,
        ClientMessage::Query(Query {
            id: "q-beads".into(),
            kind: QueryKind::Beads { goal: goal.clone() },
        }),
    )
    .await;
    let provision = loop {
        match recv(&mut ws, DEADLINE).await.expect("beads result") {
            ServerMessage::QueryResult(r) if r.id == "q-beads" => match r.kind {
                QueryResultKind::Beads { beads } => {
                    break beads
                        .into_iter()
                        .find(|b| b.id == bead)
                        .unwrap()
                        .provision
                        .expect("provision recorded at dispatch");
                }
                other => panic!("expected beads, got {other:?}"),
            },
            _ => continue,
        }
    };
    assert_eq!(provision.branch, format!("orc/bead/{}", bead.as_str()));
    assert!(
        std::path::Path::new(&provision.worktree).is_dir(),
        "a real provisioned worktree"
    );
    let want = std::fs::canonicalize(&provision.worktree).unwrap();
    assert!(
        wait_until(
            || {
                fx.server()
                    .agent_panes()
                    .ok()
                    .and_then(|panes| {
                        panes
                            .iter()
                            .find(|p| p.run_id.as_deref() == Some(run.as_str()))
                            .map(|p| p.pane_id.clone())
                    })
                    .and_then(|pane| fx.server().pane_current_path(&pane).ok())
                    .map(|cwd| std::fs::canonicalize(cwd).ok() == Some(want.clone()))
                    .unwrap_or(false)
            },
            DEADLINE,
        ),
        "the engineer's cwd must be the RECORDED worktree"
    );

    // The fold-emitted SendPrompt DELIVERED the composed brief, and the worker consumed it.
    assert!(
        wait_until(|| pane_contains(&fx, "BRIEF-RECEIVED"), DEADLINE),
        "the dispatch brief must reach the engineer and be consumed"
    );

    // The role-resolved persona was injected additively at launch (`--append-system-prompt`,
    // surfaced by the fake's deterministic `[persona]` banner line).
    assert!(
        wait_until(
            || pane_contains(&fx, "[persona] You are TEST-PERSONA"),
            DEADLINE
        ),
        "the engineer must launch with its resolved additive persona"
    );

    server.shutdown().await;
}

/// **The human producers exist**: `ProvideAnswer{on}` produces `EngineEvent::Resume` — the answer
/// is delivered down-channel to the assigned run, and the bead resumes to Building.
#[tokio::test]
async fn provide_answer_resumes_a_questioning_worker_over_the_wire() {
    let script = set_script("answer", WORKER_SCRIPT).await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot(&fx, dir.path()).await;
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    let (project, _goal, bead) = create_hierarchy(
        &mut ws,
        AutonomyPosture::Interactive,
        repo.path(),
        &worktrees,
    )
    .await;

    // A client-launched engineer inhabiting the bead goes through the SAME one launch path —
    // spawned, bound, assigned, supervised.
    let outcome = command(
        &mut ws,
        "launch",
        CommandKind::AgentControl(AgentCommand::Launch {
            harness: Harness::Fake,
            role: AgentRole::Engineer,
            inhabits: EntityRef::Bead(bead.clone()),
            label: "engineer for b1".into(),
            persona: orc_protocol::domain::PersonaRef::Role(AgentRole::Engineer),
            kickoff: None,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    let run = await_delta(&mut ws, |e| match e {
        EventKind::BeadAssigned {
            bead: b,
            run: Some(r),
        } if *b == bead => Some(r.clone()),
        _ => None,
    })
    .await;

    // The worker asks a question (the deployed status transition).
    let outcome = command(
        &mut ws,
        "question",
        CommandKind::Entity(EntityCommand::SetBeadStatus {
            project: project.clone(),
            bead: bead.clone(),
            status: DomainStatusKind::Question,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);

    // The human answers over the wire → EngineEvent::Resume: deliver + resolve + resume.
    let outcome = command(
        &mut ws,
        "answer",
        CommandKind::AgentControl(AgentCommand::ProvideAnswer {
            on: EntityRef::Bead(bead.clone()),
            text: "use postgres, not sqlite".into(),
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);

    // The worker resumes to Building…
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            (*status == DomainStatusKind::Building).then_some(())
        }
        _ => None,
    })
    .await;
    // …and the answer was DELIVERED to the assigned run and consumed by it.
    let _delivered_to = run;
    assert!(
        wait_until(|| pane_contains(&fx, "ANSWER-RECEIVED"), DEADLINE),
        "the answer must reach the worker and be consumed"
    );

    server.shutdown().await;
}

/// **An Interactive gate is releasable over the wire**: `Approve{on}` produces
/// `EngineEvent::Approve` — a goal parked at its delivery gate completes on explicit approval.
#[tokio::test]
async fn approve_releases_a_withheld_gate_over_the_wire() {
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot(&fx, dir.path()).await;
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    let (project, goal, _bead) = create_hierarchy(
        &mut ws,
        AutonomyPosture::Interactive,
        repo.path(),
        &worktrees,
    )
    .await;

    // Entering Deliver under the default involve-me gate parks: DELIVERY surfaces, nothing executes.
    let outcome = command(
        &mut ws,
        "deliver",
        CommandKind::Entity(EntityCommand::SetGoalPhase {
            project: project.clone(),
            goal: goal.clone(),
            phase: LifecyclePhase::Deliver,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    await_delta(&mut ws, |e| match e {
        EventKind::ConditionEmitted {
            kind: ConditionKind::Delivery,
            ..
        } => Some(()),
        _ => None,
    })
    .await;

    // The human releases the gate over the wire → EngineEvent::Approve → delivery completes.
    let outcome = command(
        &mut ws,
        "approve",
        CommandKind::AgentControl(AgentCommand::Approve {
            on: EntityRef::Goal(goal.clone()),
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    await_delta(&mut ws, |e| match e {
        EventKind::ConditionEmitted {
            kind: ConditionKind::GoalComplete,
            ..
        } => Some(()),
        _ => None,
    })
    .await;

    // Re-approving a released gate is a no-op (delivered exactly once) — still Applied, no panic.
    let outcome = command(
        &mut ws,
        "approve-again",
        CommandKind::AgentControl(AgentCommand::Approve {
            on: EntityRef::Goal(goal.clone()),
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);

    server.shutdown().await;
}

/// **The worker-signal slice of the golden path**: a dispatched engineer that signals
/// `NeedsReview` over the structured channel enters the always-on dev review — the bead moves to
/// Reviewing and the fold-emitted reviewer `Launch` ACTUALLY SPAWNS through the one launch path
/// (the reviewer-verdict producer is `wire-agent-domain-signals`' half; the spawn is this change's).
#[tokio::test]
async fn a_needs_review_signal_enters_dev_review_and_spawns_a_reviewer() {
    let script = set_script("review", NEEDS_REVIEW_SCRIPT).await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot_with(
        &fx,
        dir.path(),
        OrchestrationConfig {
            harness: Harness::Fake,
            ..OrchestrationConfig::default()
        },
        true, // the structured transcript channel carries the worker signals
    )
    .await;
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    let (project, goal, bead) =
        create_hierarchy(&mut ws, AutonomyPosture::Yolo, repo.path(), &worktrees).await;
    let outcome = command(
        &mut ws,
        "dispatch",
        CommandKind::Entity(EntityCommand::SetGoalPhase {
            project: project.clone(),
            goal: goal.clone(),
            phase: LifecyclePhase::Dispatch,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);

    // The engineer spawns, works its brief, and signals NeedsReview → the bead enters Reviewing…
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            (*status == DomainStatusKind::Reviewing).then_some(())
        }
        _ => None,
    })
    .await;
    // …and the fold-emitted reviewer Launch SPAWNS — a real, supervised, bead-bound run (previously
    // the silent drop meant a bead could park in Reviewing forever with no reviewer).
    await_delta(&mut ws, |e| match e {
        EventKind::AgentSpawned { role, .. } if *role == AgentRole::Reviewer => Some(()),
        _ => None,
    })
    .await;
    assert!(
        wait_until(
            || fx
                .server()
                .agent_panes()
                .map(|p| p.iter().filter(|p| !p.dead).count() >= 2)
                .unwrap_or(false),
            DEADLINE,
        ),
        "engineer + reviewer are live panes"
    );

    server.shutdown().await;
}

/// An engineer that works its brief, signals NeedsReview, then — after the round-1 feedback —
/// awaits the test's explicit "proceed" before re-signalling (so the test can swap the reviewer
/// script deterministically between rounds; no sleeps, no races).
const TWO_ROUND_ENGINEER_SCRIPT: &str = r#"[
    {"step":"await_keys","pattern":"Assignment"},
    {"step":"output","text":"BRIEF-RECEIVED"},
    {"step":"signal","signal":{"type":"worker_signal","signal":"Working"}},
    {"step":"signal","signal":{"type":"worker_signal","signal":"NeedsReview"}},
    {"step":"await_keys","pattern":"Review feedback"},
    {"step":"output","text":"FEEDBACK-RECEIVED"},
    {"step":"await_keys","pattern":"proceed"},
    {"step":"signal","signal":{"type":"worker_signal","signal":"Working"}},
    {"step":"signal","signal":{"type":"worker_signal","signal":"NeedsReview"}},
    {"step":"idle"}
]"#;

/// A reviewer that consumes its kickoff brief and requests changes (round 1)…
const CHANGES_REQUESTED_REVIEWER_SCRIPT: &str = r#"[
    {"step":"await_keys","pattern":"Review"},
    {"step":"output","text":"REVIEWING"},
    {"step":"signal","signal":{"type":"reviewer_verdict","verdict":"ChangesRequested","feedback":"tighten the types"}},
    {"step":"idle"}
]"#;

/// …and one that approves (round 2; the test swaps the script file's content between rounds).
const APPROVED_REVIEWER_SCRIPT: &str = r#"[
    {"step":"await_keys","pattern":"Review"},
    {"step":"output","text":"REVIEWING"},
    {"step":"signal","signal":{"type":"reviewer_verdict","verdict":"Approved"}},
    {"step":"idle"}
]"#;

/// **A review round closes end-to-end live** (the deployed gap, shut): the reviewer's verdict is
/// observed from the recorded marker on the structured channel, produced as `EngineEvent::Reviewed`
/// with the **spawn-bound round**, and folded — round 1's ChangesRequested delivers the feedback
/// down-channel, resets the bead to Building, and **reaps the superseded reviewer**; round 2's
/// Approved ff-merges against the REAL repo and the bead reaches Done. Real tmux + real git + real
/// SQLite, two distinct reviewer runs, both consumed by their verdicts.
#[tokio::test]
async fn a_reviewer_verdict_closes_the_review_round_end_to_end() {
    let (script, reviewer_script) = set_scripts(
        "round",
        TWO_ROUND_ENGINEER_SCRIPT,
        Some(CHANGES_REQUESTED_REVIEWER_SCRIPT),
    )
    .await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot_with(
        &fx,
        dir.path(),
        OrchestrationConfig {
            harness: Harness::Fake,
            ..OrchestrationConfig::default()
        },
        true, // the structured channel carries the domain signals
    )
    .await;
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    let (project, goal, bead) =
        create_hierarchy(&mut ws, AutonomyPosture::Yolo, repo.path(), &worktrees).await;
    let outcome = command(
        &mut ws,
        "dispatch",
        CommandKind::Entity(EntityCommand::SetGoalPhase {
            project: project.clone(),
            goal: goal.clone(),
            phase: LifecyclePhase::Dispatch,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);

    // The engineer spawns, is assigned, works, and signals NeedsReview → Reviewing (round 1)…
    let engineer = await_delta(&mut ws, |e| match e {
        EventKind::BeadAssigned {
            bead: b,
            run: Some(r),
        } if *b == bead => Some(r.clone()),
        _ => None,
    })
    .await;
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            (*status == DomainStatusKind::Reviewing).then_some(())
        }
        _ => None,
    })
    .await;
    // …and the round-1 reviewer spawns (its round bound at spawn, in the store).
    let reviewer1 = await_delta(&mut ws, |e| match e {
        EventKind::AgentSpawned { run, role, .. } if *role == AgentRole::Reviewer => {
            Some(run.clone())
        }
        _ => None,
    })
    .await;

    // Round 1 closes on the observed ChangesRequested verdict: the superseded reviewer is REAPED
    // (via the existing Halt path — zero leaked round-1 reviewer)…
    let reaped = await_delta(&mut ws, |e| match e {
        EventKind::AgentReaped { run } => Some(run.clone()),
        _ => None,
    })
    .await;
    assert_eq!(
        reaped, reviewer1,
        "the round-1 reviewer is reaped at RequestChanges"
    );
    // …the bead resets to Building, and the feedback reaches the ENGINEER down-channel.
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            (*status == DomainStatusKind::Building).then_some(())
        }
        _ => None,
    })
    .await;
    assert!(
        wait_until(|| pane_contains(&fx, "FEEDBACK-RECEIVED"), DEADLINE),
        "the verdict's feedback must reach the engineer and be consumed"
    );

    // The engineer's round-2 labor: a real commit in the RECORDED worktree (so the approval's
    // ff-merge moves the goal branch for real).
    let provision = bead_provision(&mut ws, &goal, &bead).await;
    commit_work(&provision.worktree, "work.rs");

    // Swap the reviewer behavior for round 2 (the file content; the env-snapshotted path is fixed),
    // then release the engineer to re-signal.
    std::fs::write(&reviewer_script, APPROVED_REVIEWER_SCRIPT).unwrap();
    let outcome = command(
        &mut ws,
        "proceed",
        CommandKind::AgentControl(AgentCommand::SendPrompt {
            run: engineer.clone(),
            text: "feedback addressed — proceed".into(),
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);

    // Round 2: Reviewing again, a NEW reviewer run, its Approved verdict — reaped + YOLO ff-merge.
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            (*status == DomainStatusKind::Reviewing).then_some(())
        }
        _ => None,
    })
    .await;
    let reviewer2 = await_delta(&mut ws, |e| match e {
        EventKind::AgentSpawned { run, role, .. } if *role == AgentRole::Reviewer => {
            Some(run.clone())
        }
        _ => None,
    })
    .await;
    assert_ne!(reviewer2, reviewer1, "each round launches a NEW reviewer");
    let reaped = await_delta(&mut ws, |e| match e {
        EventKind::AgentReaped { run } => Some(run.clone()),
        _ => None,
    })
    .await;
    assert_eq!(reaped, reviewer2, "the verdict consumes its reviewer");
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            (*status == DomainStatusKind::Done).then_some(())
        }
        _ => None,
    })
    .await;
    // The approval's ff-merge ran against the REAL repo: the goal branch advanced past main.
    let goal_tip = repo.git(&["rev-parse", "orc/goal/g"]).unwrap();
    let main_tip = repo.git(&["rev-parse", "main"]).unwrap();
    assert_ne!(
        goal_tip.stdout, main_tip.stdout,
        "the approved work merged into the goal branch"
    );

    server.shutdown().await;
}

/// **M1 — the "headless golden path"** (the integration milestone this change is the largest part
/// of): a YOLO fake-agent goal runs `CreateProject → CreateGoal → CreateBead → dispatch (real
/// spawn, worktree cwd, persona) → work → NeedsReview → reviewer verdict → ff-merge → Done →
/// Deliver → GOAL_COMPLETE` on real tmux + git.
///
/// Everything through the reviewer SPAWN is live today (this change). The remaining links are the
/// two sibling cores: `wire-agent-domain-signals` (the reviewer-verdict producer — nothing builds
/// `EngineEvent::Reviewed` on the live path yet, so the run parks in Reviewing) and
/// `add-config-resolution` (the `.orc/config` seed this test emulates via the composition root's
/// `orch_base` + the per-goal involve override). Un-ignore when both land.
#[tokio::test]
#[ignore = "M1 is gated on the sibling cores: wire-agent-domain-signals (reviewer-verdict producer) + add-config-resolution (.orc/config seed)"]
async fn m1_headless_golden_path() {
    let script = set_script("m1", NEEDS_REVIEW_SCRIPT).await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot_with(
        &fx,
        dir.path(),
        // The YOLO `.orc/config` shape, emulated at the composition-root seam until the
        // config-resolution loader seeds it per project.
        OrchestrationConfig {
            harness: Harness::Fake,
            delivery: orc_engine::Hook::new("announce completion to the user"),
            involve_in_delivery: orc_engine::InvolveGate::Never,
            ..OrchestrationConfig::default()
        },
        true,
    )
    .await;
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    let (project, goal, bead) =
        create_hierarchy(&mut ws, AutonomyPosture::Yolo, repo.path(), &worktrees).await;

    // Dispatch: real spawn in the provisioned worktree, with the resolved persona.
    let outcome = command(
        &mut ws,
        "dispatch",
        CommandKind::Entity(EntityCommand::SetGoalPhase {
            project: project.clone(),
            goal: goal.clone(),
            phase: LifecyclePhase::Dispatch,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);

    // work → NeedsReview → reviewer spawn → (verdict: the domain-signals sibling) → YOLO ff-merge
    // → Done — the cross-system "done" definition lands on the wire.
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            (*status == DomainStatusKind::Done).then_some(())
        }
        _ => None,
    })
    .await;
    // All beads done → (no goal review configured) → Deliver, and the configured pipeline with the
    // opted-out involve gate completes the goal: GOAL_COMPLETE.
    await_delta(&mut ws, |e| match e {
        EventKind::GoalPhaseSet { goal: g, phase } if *g == goal => {
            (*phase == LifecyclePhase::Deliver).then_some(())
        }
        _ => None,
    })
    .await;
    await_delta(&mut ws, |e| match e {
        EventKind::ConditionEmitted {
            kind: ConditionKind::GoalComplete,
            ..
        } => Some(()),
        _ => None,
    })
    .await;
    // The goal branch contains the bead's work (the ff-merge ran against the REAL repo).
    let goal_tip = repo.git(&["rev-parse", "orc/goal/g"]).unwrap();
    let main_tip = repo.git(&["rev-parse", "main"]).unwrap();
    assert_ne!(
        goal_tip.stdout, main_tip.stdout,
        "work merged into the goal branch"
    );

    server.shutdown().await;
}
