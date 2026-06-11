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
    let personas = dir.join("personas");
    std::fs::create_dir_all(&personas).unwrap();
    std::fs::write(
        personas.join("engineer.md"),
        "You are TEST-PERSONA, the Orc engineer.\n",
    )
    .unwrap();
    serve(
        ServeConfig {
            token: "test-token".into(),
            db: Db::open(&dir.join("orc.sqlite")).unwrap(),
            version: "test".into(),
            // The composition root's seam: fold-emitted launches use the fake harness here.
            orch_base: OrchestrationConfig {
                harness: Harness::Fake,
                ..OrchestrationConfig::default()
            },
        },
        orcd::TmuxAgentHost::new(fx.server().clone(), fake_agent_bin())
            .with_personas_dir(Some(personas)),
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

/// Script every fake-agent spawned by these tests as a real *worker*: it draws its ready prompt,
/// consumes the pasted brief (a real CLI awaits input — the write path's affirmative readiness gate
/// keys on the drawn prompt), confirms it, then awaits the down-channel answer. Set once for the
/// whole test process (panes inherit the env via the per-test private tmux server).
fn script_engineers() {
    static ONCE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        let path = std::env::temp_dir().join(format!("orc-live-exec-{}.json", std::process::id()));
        std::fs::write(
            &path,
            r#"[
                {"step":"await_keys","pattern":"Assignment"},
                {"step":"output","text":"BRIEF-RECEIVED"},
                {"step":"await_keys","pattern":"postgres"},
                {"step":"output","text":"ANSWER-RECEIVED"},
                {"step":"idle"}
            ]"#,
        )
        .unwrap();
        std::env::set_var("ORC_FAKE_SCRIPT", &path);
    });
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
    script_engineers();
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot(&fx, dir.path()).await;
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
    script_engineers();
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot(&fx, dir.path()).await;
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
