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
use orc_harness::{fake_agent_bin, wait_until, GitFixture, TmuxFixture};
use orc_protocol::domain::{
    AgentCommand, AgentRole, AutonomyPosture, BeadId, CommandKind, ConditionCause, ConditionKind,
    DomainStatusKind, EntityCommand, EntityRef, EventKind, GateKind, GoalId, Harness,
    IdempotencyKey, LifecyclePhase, Plan, PlanMode, PlannedBead, ProjectId, WorkspaceId,
};
use orc_protocol::wire::{
    ClientMessage, Command, CommandOutcome, Query, QueryKind, QueryResultKind, ServerMessage,
    Subscribe, Topic,
};
use orc_store::{Db, SYSTEM_PROJECT_ID, SYSTEM_WORKSPACE_ID};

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

/// Boot a daemon over a tmux fixture with a personas dir carrying a deterministic engineer persona
/// (role-resolved, injected additively). Each project's orchestration config comes from its REAL
/// `.orc/config` — the loader is the only door (no composition-root template exists).
async fn boot(fx: &TmuxFixture, dir: &std::path::Path) -> RunningServer {
    boot_with(fx, dir, false).await
}

/// As [`boot`], with the structured-transcript channel toggled (the domain-signal substrate —
/// enabled for the tests that drive `DomainSignal`s).
async fn boot_with(fx: &TmuxFixture, dir: &std::path::Path, transcripts: bool) -> RunningServer {
    let personas = dir.join("personas");
    std::fs::create_dir_all(&personas).unwrap();
    std::fs::write(
        personas.join("engineer.md"),
        "You are TEST-PERSONA, the Orc engineer.\n",
    )
    .unwrap();
    let host = orcd::TmuxAgentHost::new(fx.server().clone(), fake_agent_bin())
        .with_personas_dir(Some(personas))
        .with_transcripts_dir(transcripts.then(|| dir.join("transcripts")))
        // The durable terminal-output log is always on (BF-4) — the AgentStream tails it.
        .with_logs_dir(Some(dir.join("logs")));
    serve(
        ServeConfig {
            token: "test-token".into(),
            db: Db::open(&dir.join("orc.sqlite")).unwrap(),
            version: "test".into(),
            // No root tier: each project's `.orc/config` carries everything these tests need.
            config_root: None,
            health_policy: orc_engine::HealthPolicy::default(),
        },
        host,
        0,
    )
    .await
    .unwrap()
}

/// The fake-fleet `.orc/config` (Interactive posture; the fake harness drives every launch).
const FAKE_CONFIG: &str = "[defaults]\nagent_cmd = \"fake\"\n";

/// The YOLO fake-fleet `.orc/config` (auto-proceed at every binary gate).
const YOLO_FAKE_CONFIG: &str = "posture = \"yolo\"\n[defaults]\nagent_cmd = \"fake\"\n";

async fn connect(server: &RunningServer) -> WsStream {
    let (mut ws, _) = tokio_tungstenite::connect_async(server.ws_url("test-token"))
        .await
        .unwrap();
    send(
        &mut ws,
        ClientMessage::Subscribe(Subscribe {
            project: ProjectId::new(SYSTEM_PROJECT_ID),
            topic: Topic::Fleet,
            from: None,
        }),
    )
    .await;
    ws
}

/// Create project → goal → bead over the wire (the project orchestrating a REAL git repo), with
/// the project's REAL `.orc/config` written before creation (the loader resolves it at the
/// `ProjectCreated` seed point — posture/harness/gates have no other door), returning their minted
/// ids.
async fn create_hierarchy(
    ws: &mut WsStream,
    config: &str,
    repo: &std::path::Path,
    worktree_root: &std::path::Path,
) -> (ProjectId, GoalId, BeadId) {
    let orc_dir = repo.join(".orc");
    std::fs::create_dir_all(&orc_dir).unwrap();
    std::fs::write(orc_dir.join("config"), config).unwrap();
    // Unique command ids per call (the wire envelope is idempotent — a reused id would replay).
    static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let outcome = command(
        ws,
        &format!("create-project-{n}"),
        CommandKind::Entity(EntityCommand::CreateProject {
            workspace: WorkspaceId::new(SYSTEM_WORKSPACE_ID),
            name: "live".into(),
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
    // The loader's resolution follows creation in the total order — the posture's ONE home.
    await_delta(ws, |e| match e {
        EventKind::ProjectConfigResolved { project: p, .. } if *p == project => Some(()),
        _ => None,
    })
    .await;

    let outcome = command(
        ws,
        &format!("create-goal-{n}"),
        CommandKind::Entity(EntityCommand::CreateGoal {
            project: project.clone(),
            name: "g".into(),
            branch: "orc/goal/g".into(),
            phase: LifecyclePhase::Build,
            involve: Default::default(),
            planning_seed: None,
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
        &format!("create-bead-{n}"),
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

/// Create project → goal at `phase` (NO bead — the co-planning rail decomposes the plan into beads),
/// with the project's real `.orc/config` written before creation. At the rail-start phase
/// (`Investigate`) this provisions the goal's Captain + Scout via the fold (no hand-launch). Returns
/// the minted ids.
async fn create_project_and_goal(
    ws: &mut WsStream,
    config: &str,
    repo: &std::path::Path,
    worktree_root: &std::path::Path,
    phase: LifecyclePhase,
) -> (ProjectId, GoalId) {
    let orc_dir = repo.join(".orc");
    std::fs::create_dir_all(&orc_dir).unwrap();
    std::fs::write(orc_dir.join("config"), config).unwrap();
    static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = 1000 + SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let outcome = command(
        ws,
        &format!("create-project-{n}"),
        CommandKind::Entity(EntityCommand::CreateProject {
            workspace: WorkspaceId::new(SYSTEM_WORKSPACE_ID),
            name: "live".into(),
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
    await_delta(ws, |e| match e {
        EventKind::ProjectConfigResolved { project: p, .. } if *p == project => Some(()),
        _ => None,
    })
    .await;
    let outcome = command(
        ws,
        &format!("create-goal-{n}"),
        CommandKind::Entity(EntityCommand::CreateGoal {
            project: project.clone(),
            name: "g".into(),
            branch: "orc/goal/g".into(),
            phase,
            involve: Default::default(),
            planning_seed: None,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    let goal = await_delta(ws, |e| match e {
        EventKind::GoalCreated { goal, .. } => Some(goal.clone()),
        _ => None,
    })
    .await;
    (project, goal)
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
/// Serializes the env-snapshot window across parallel tests in this binary (the tmux server
/// snapshots its environment at boot; the guard deliberately spans the boot await).
static SCRIPT_ENV: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn set_script(name: &str, script: &str) -> tokio::sync::MutexGuard<'static, ()> {
    set_scripts(name, script, None).await.0
}

/// Script the fake fleet **per role** for a rail that spans phases — each `(ROLE, script)` sets
/// `ORC_FAKE_SCRIPT_<ROLE>` (e.g. `SCOUT`, `BOARDMEMBER`, `CAPTAIN`, `ENGINEER`, `REVIEWER`), so a
/// single daemon-spawned fleet behaves per role across Investigate → Plan → … → Deliver. Every
/// role-scoped var this binary uses is cleared first so nothing leaks across a sibling test's boot
/// window. Returns the env guard (held across the boot await, per the snapshot contract).
async fn set_rail_scripts(
    name: &str,
    scripts: &[(&str, &str)],
) -> tokio::sync::MutexGuard<'static, ()> {
    let guard = SCRIPT_ENV.lock().await;
    for role in ["SCOUT", "CAPTAIN", "BOARDMEMBER", "ENGINEER", "REVIEWER"] {
        std::env::remove_var(format!("ORC_FAKE_SCRIPT_{role}"));
    }
    std::env::remove_var("ORC_FAKE_SCRIPT");
    for (role, script) in scripts {
        let path = std::env::temp_dir().join(format!(
            "orc-live-{}-{name}-{role}.json",
            std::process::id()
        ));
        std::fs::write(&path, script).unwrap();
        std::env::set_var(format!("ORC_FAKE_SCRIPT_{role}"), &path);
    }
    guard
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
    let guard = SCRIPT_ENV.lock().await;
    let path = std::env::temp_dir().join(format!("orc-live-{}-{name}.json", std::process::id()));
    std::fs::write(&path, script).unwrap();
    std::env::set_var("ORC_FAKE_SCRIPT", &path);
    // Clear the rail's role-scoped overrides so a board/rail test never leaks them into this boot
    // window (a role-scoped var wins over `ORC_FAKE_SCRIPT`).
    for role in ["SCOUT", "CAPTAIN", "BOARDMEMBER", "ENGINEER"] {
        std::env::remove_var(format!("ORC_FAKE_SCRIPT_{role}"));
    }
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
        create_hierarchy(&mut ws, YOLO_FAKE_CONFIG, repo.path(), &worktrees).await;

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
            assert_eq!(status.kind(), DomainStatusKind::Building);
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
            project: project.clone(),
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
    let (project, _goal, bead) =
        create_hierarchy(&mut ws, FAKE_CONFIG, repo.path(), &worktrees).await;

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
            (status.kind() == DomainStatusKind::Building).then_some(())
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
    let (project, goal, _bead) =
        create_hierarchy(&mut ws, FAKE_CONFIG, repo.path(), &worktrees).await;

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
            plan_version: None,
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
            plan_version: None,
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
    let server = boot_with(&fx, dir.path(), true).await; // the structured channel carries the signals
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    let (project, goal, bead) =
        create_hierarchy(&mut ws, YOLO_FAKE_CONFIG, repo.path(), &worktrees).await;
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
            (status.kind() == DomainStatusKind::Reviewing).then_some(())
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
    let server = boot_with(&fx, dir.path(), true).await; // the structured channel carries the signals
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    let (project, goal, bead) =
        create_hierarchy(&mut ws, YOLO_FAKE_CONFIG, repo.path(), &worktrees).await;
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
            (status.kind() == DomainStatusKind::Reviewing).then_some(())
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
            (status.kind() == DomainStatusKind::Building).then_some(())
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
            (status.kind() == DomainStatusKind::Reviewing).then_some(())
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
            (status.kind() == DomainStatusKind::Done).then_some(())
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

/// An engineer for the golden path: works its brief, then awaits the test's cue (the moment its
/// real commit lands in the worktree) before signalling NeedsReview.
const M1_ENGINEER_SCRIPT: &str = r#"[
    {"step":"await_keys","pattern":"Assignment"},
    {"step":"output","text":"BRIEF-RECEIVED"},
    {"step":"signal","signal":{"type":"worker_signal","signal":"Working"}},
    {"step":"await_keys","pattern":"proceed"},
    {"step":"output","text":"work landed"},
    {"step":"signal","signal":{"type":"worker_signal","signal":"NeedsReview"}},
    {"step":"idle"}
]"#;

/// **M1 — the "headless golden path"** (the integration milestone): a goal driven END TO END by a
/// real YOLO `.orc/config` in the project repo — `CreateProject → CreateGoal → CreateBead →
/// dispatch (real spawn, worktree cwd, persona) → work → NeedsReview → reviewer verdict → ff-merge
/// → Done → Deliver → GOAL_COMPLETE` — on real tmux + real git, no human input anywhere.
#[tokio::test]
async fn m1_headless_golden_path() {
    let (script, _reviewer) =
        set_scripts("m1", M1_ENGINEER_SCRIPT, Some(APPROVED_REVIEWER_SCRIPT)).await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot_with(&fx, dir.path(), true).await;
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    // The YOLO `.orc/config` that drives the whole run: auto-proceed at every binary gate, the
    // fake harness, a configured delivery pipeline with the involve gate opted out — so the goal
    // completes with zero human involvement.
    let m1_config = concat!(
        "posture = \"yolo\"\n",
        "[defaults]\nagent_cmd = \"fake\"\n",
        "[delivery.goal]\n",
        "on_completion_instructions = \"announce completion to the user\"\n",
        "when_to_involve_user_in_delivery = \"never\"\n",
    );
    let (project, goal, bead) = create_hierarchy(&mut ws, m1_config, repo.path(), &worktrees).await;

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

    // The engineer spawns + is assigned; its labor is a REAL commit in the RECORDED worktree.
    let engineer = await_delta(&mut ws, |e| match e {
        EventKind::BeadAssigned {
            bead: b,
            run: Some(r),
        } if *b == bead => Some(r.clone()),
        _ => None,
    })
    .await;
    assert!(
        wait_until(|| pane_contains(&fx, "BRIEF-RECEIVED"), DEADLINE),
        "the dispatch brief reached the engineer"
    );
    let provision = bead_provision(&mut ws, &goal, &bead).await;
    commit_work(&provision.worktree, "feature.rs");
    let outcome = command(
        &mut ws,
        "m1-proceed",
        CommandKind::AgentControl(AgentCommand::SendPrompt {
            run: engineer,
            text: "work committed — proceed".into(),
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);

    // work → NeedsReview → reviewer spawn → the observed verdict (round-bound) → YOLO ff-merge
    // → Done — the cross-system "done" definition lands on the wire.
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            (status.kind() == DomainStatusKind::Done).then_some(())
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

/// **A goal-tier review round closes end-to-end live** (M2 — the deployed goal reviewer was DEAD:
/// its verdict warn-dropped on a NULL bound round). With goal review configured + involve=never, the
/// bead completes, the goal enters Review (round 1), a **goal reviewer spawns with its kickoff**
/// (`config.goal_review` + judgment — never `None`, so it does not park), its observed Approved
/// verdict is produced as `EngineEvent::Reviewed` **bound to the authoritative goal round** and folds
/// LIVE — advancing the goal to Deliver (the verdict was NOT warn-dropped). Real tmux + git + SQLite.
#[tokio::test]
async fn a_goal_review_round_closes_end_to_end_live() {
    let (script, _reviewer) = set_scripts(
        "goalrev",
        M1_ENGINEER_SCRIPT,
        Some(APPROVED_REVIEWER_SCRIPT),
    )
    .await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot_with(&fx, dir.path(), true).await;
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    // YOLO + goal review CONFIGURED with involve=never (the verdict advances with no human pause) +
    // a configured delivery opted out — so the goal-review pass flows straight through to completion.
    let config = concat!(
        "posture = \"yolo\"\n",
        "[defaults]\nagent_cmd = \"fake\"\n",
        "[review.goal]\n",
        "review_instructions = \"review the whole goal branch for cohesion\"\n",
        "when_to_involve_user_in_goal_review = \"never\"\n",
        "[delivery.goal]\n",
        "on_completion_instructions = \"announce completion to the user\"\n",
        "when_to_involve_user_in_delivery = \"never\"\n",
    );
    let (project, goal, bead) = create_hierarchy(&mut ws, config, repo.path(), &worktrees).await;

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

    // The engineer spawns + commits real work; the dev review approves → ff-merge → bead Done.
    let engineer = await_delta(&mut ws, |e| match e {
        EventKind::BeadAssigned {
            bead: b,
            run: Some(r),
        } if *b == bead => Some(r.clone()),
        _ => None,
    })
    .await;
    let provision = bead_provision(&mut ws, &goal, &bead).await;
    commit_work(&provision.worktree, "feature.rs");
    let outcome = command(
        &mut ws,
        "goalrev-proceed",
        CommandKind::AgentControl(AgentCommand::SendPrompt {
            run: engineer,
            text: "work committed — proceed".into(),
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            (status.kind() == DomainStatusKind::Done).then_some(())
        }
        _ => None,
    })
    .await;

    // All beads Done → the goal enters Review (the goal-review gate, configured), launching a goal
    // reviewer with its kickoff (never `None`).
    await_delta(&mut ws, |e| match e {
        EventKind::GoalPhaseSet { goal: g, phase } if *g == goal => {
            (*phase == LifecyclePhase::Review).then_some(())
        }
        _ => None,
    })
    .await;
    // The goal reviewer's Approved verdict folds LIVE (bound to goal round 1, NOT warn-dropped) →
    // the goal advances to Deliver. This delta arriving is the proof the dead goal-tier path is shut
    // (and that the goal reviewer consumed its kickoff — otherwise it would never emit the verdict).
    await_delta(&mut ws, |e| match e {
        EventKind::GoalPhaseSet { goal: g, phase } if *g == goal => {
            (*phase == LifecyclePhase::Deliver).then_some(())
        }
        _ => None,
    })
    .await;
    // Delivery (configured + opted out) completes the goal.
    await_delta(&mut ws, |e| match e {
        EventKind::ConditionEmitted {
            kind: ConditionKind::GoalComplete,
            ..
        } => Some(()),
        _ => None,
    })
    .await;

    server.shutdown().await;
}

/// **Posture has one home and replay is safe by construction**: a project whose `.orc/config` sets
/// YOLO is created (the loader emits `ProjectConfigResolved` after `ProjectCreated` in the total
/// order; the `autonomy` column is its projection), the daemon restarts over the same store, and
/// the posture survives — re-resolved at boot, with no `CreateProject` carrier to fight it.
#[tokio::test]
async fn posture_is_resolved_from_config_and_survives_a_daemon_restart() {
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot(&fx, dir.path()).await;
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    let (project, _goal, _bead) =
        create_hierarchy(&mut ws, YOLO_FAKE_CONFIG, repo.path(), &worktrees).await;

    // The served view reflects the RESOLVED posture (the column is a projection of config).
    send(
        &mut ws,
        ClientMessage::Query(Query {
            id: "q-projects".into(),
            kind: QueryKind::Projects,
        }),
    )
    .await;
    loop {
        match recv(&mut ws, DEADLINE).await.expect("projects result") {
            ServerMessage::QueryResult(r) if r.id == "q-projects" => match r.kind {
                QueryResultKind::Projects { projects } => {
                    let view = projects.into_iter().find(|p| p.id == project).unwrap();
                    assert_eq!(
                        view.autonomy,
                        AutonomyPosture::Yolo,
                        "the column projects the config"
                    );
                    break;
                }
                other => panic!("expected projects, got {other:?}"),
            },
            _ => continue,
        }
    }

    // Restart the daemon over the SAME store + tmux server: boot re-resolves every project's
    // config (the second standing seed point) — the resolution replays after creation in the total
    // order, never against it.
    server.shutdown().await;
    let server = boot(&fx, dir.path()).await;
    let mut ws = connect(&server).await;
    // The boot's re-resolution is on the durable log too.
    send(
        &mut ws,
        ClientMessage::Query(Query {
            id: "q-projects-2".into(),
            kind: QueryKind::Projects,
        }),
    )
    .await;
    loop {
        match recv(&mut ws, DEADLINE).await.expect("projects result") {
            ServerMessage::QueryResult(r) if r.id == "q-projects-2" => match r.kind {
                QueryResultKind::Projects { projects } => {
                    let view = projects.into_iter().find(|p| p.id == project).unwrap();
                    assert_eq!(
                        view.autonomy,
                        AutonomyPosture::Yolo,
                        "the posture survives the restart (re-resolved at boot; replay-safe)"
                    );
                    break;
                }
                other => panic!("expected projects, got {other:?}"),
            },
            _ => continue,
        }
    }

    server.shutdown().await;
}

/// **Two projects with different caps are each honored, live, from real config files**: project A
/// (`max_workers = 1`) dispatches one engineer + throttles; project B (`max_workers = 2`) — booted
/// from its own `.orc/config` — dispatches both of its beads. The cap is read from each project's
/// resolved slice; no fleet singleton exists to fight over.
#[tokio::test]
async fn two_projects_with_different_caps_are_each_honored_live() {
    let script = set_script("caps", WORKER_SCRIPT).await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot(&fx, dir.path()).await;
    drop(script);
    let mut ws = connect(&server).await;

    let cap_config = |cap: u32| {
        format!("posture = \"yolo\"\n[defaults]\nagent_cmd = \"fake\"\nmax_workers = {cap}\n")
    };
    let repo_a = GitFixture::new().unwrap();
    let repo_b = GitFixture::new().unwrap();
    let (project_a, goal_a, _bead) = create_hierarchy(
        &mut ws,
        &cap_config(1),
        repo_a.path(),
        &dir.path().join("wt-a"),
    )
    .await;
    let (project_b, goal_b, _bead) = create_hierarchy(
        &mut ws,
        &cap_config(2),
        repo_b.path(),
        &dir.path().join("wt-b"),
    )
    .await;
    // A second bead in each project (2 ready beads vs caps of 1 and 2).
    for (n, project, goal) in [("a2", &project_a, &goal_a), ("b2", &project_b, &goal_b)] {
        let outcome = command(
            &mut ws,
            &format!("bead-{n}"),
            CommandKind::Entity(EntityCommand::CreateBead {
                project: project.clone(),
                goal: goal.clone(),
                title: format!("bead {n}"),
                description: "more work".into(),
                acceptance_criteria: "done".into(),
            }),
        )
        .await;
        assert_eq!(outcome, CommandOutcome::Applied);
        await_delta(&mut ws, |e| match e {
            EventKind::BeadCreated { bead, .. } => Some(bead.clone()),
            _ => None,
        })
        .await;
    }
    // Dispatch project A (cap 1): exactly ONE engineer assignment + a CAPACITY throttle.
    let outcome = command(
        &mut ws,
        "dispatch-a",
        CommandKind::Entity(EntityCommand::SetGoalPhase {
            project: project_a.clone(),
            goal: goal_a.clone(),
            phase: LifecyclePhase::Dispatch,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    await_delta(&mut ws, |e| match e {
        EventKind::BeadAssigned { run: Some(_), .. } => Some(()),
        _ => None,
    })
    .await;
    await_delta(&mut ws, |e| match e {
        EventKind::ConditionEmitted {
            kind: ConditionKind::Capacity,
            ..
        } => Some(()),
        _ => None,
    })
    .await;

    // Dispatch project B (cap 2): BOTH beads assigned — A's running engineer never counted
    // against B's cap (per-project, not fleet-wide).
    let outcome = command(
        &mut ws,
        "dispatch-b",
        CommandKind::Entity(EntityCommand::SetGoalPhase {
            project: project_b.clone(),
            goal: goal_b.clone(),
            phase: LifecyclePhase::Dispatch,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    for _ in 0..2 {
        await_delta(&mut ws, |e| match e {
            EventKind::BeadAssigned { run: Some(_), .. } => Some(()),
            _ => None,
        })
        .await;
    }

    server.shutdown().await;
}

/// **A withheld merge gate survives a daemon restart and releases** (the headline continuity DoD):
/// under an Interactive merge gate, an approved bead's ff-merge is withheld as a DURABLE
/// `GateKind::Merge` gate (M2's record). The daemon restarts over the same store + tmux; the rebuild
/// **hydrates** the withheld gate from the durable record (the deployed in-memory bool was lost,
/// stranding the bead in Reviewing with a no-op `Approve`). After the restart the human's
/// `Approve{on=bead}` releases it and the ff-merge runs against the REAL repo — the bead reaches Done.
#[tokio::test]
async fn a_withheld_merge_gate_survives_a_restart_and_releases() {
    let (script, _reviewer) = set_scripts(
        "mergegate",
        M1_ENGINEER_SCRIPT,
        Some(APPROVED_REVIEWER_SCRIPT),
    )
    .await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot_with(&fx, dir.path(), true).await;
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    // Interactive posture, dispatch auto (so the engineer launches headlessly), merge ask (so the
    // approved ff-merge withholds the durable gate).
    let config = concat!(
        "[defaults]\nagent_cmd = \"fake\"\n",
        "[approval]\nask_before_dispatching = \"auto\"\nask_before_merging = \"ask\"\n",
    );
    let (project, goal, bead) = create_hierarchy(&mut ws, config, repo.path(), &worktrees).await;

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

    let engineer = await_delta(&mut ws, |e| match e {
        EventKind::BeadAssigned {
            bead: b,
            run: Some(r),
        } if *b == bead => Some(r.clone()),
        _ => None,
    })
    .await;
    let provision = bead_provision(&mut ws, &goal, &bead).await;
    commit_work(&provision.worktree, "feature.rs");
    let outcome = command(
        &mut ws,
        "proceed",
        CommandKind::AgentControl(AgentCommand::SendPrompt {
            run: engineer,
            text: "work committed — proceed".into(),
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);

    // The dev reviewer approves → the merge gate WITHHOLDS the ff-merge (durable record written).
    await_delta(&mut ws, |e| match e {
        EventKind::GateWithheld {
            kind: GateKind::Merge,
            on,
        } if *on == EntityRef::Bead(bead.clone()) => Some(()),
        _ => None,
    })
    .await;

    // ── Restart the daemon over the SAME store + tmux server. ──
    server.shutdown().await;
    let server = boot_with(&fx, dir.path(), true).await;
    let mut ws = connect(&server).await;

    // The withheld gate was rebuilt from the durable record: the human's Approve releases it and the
    // ff-merge runs (the deployed bool would have made this Approve a no-op — bead stuck in Reviewing).
    let outcome = command(
        &mut ws,
        "approve-after-restart",
        CommandKind::AgentControl(AgentCommand::Approve {
            on: EntityRef::Bead(bead.clone()),
            plan_version: None,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            (status.kind() == DomainStatusKind::Done).then_some(())
        }
        _ => None,
    })
    .await;
    // The released gate's ff-merge moved the goal branch against the REAL repo.
    let goal_tip = repo.git(&["rev-parse", "orc/goal/g"]).unwrap();
    let main_tip = repo.git(&["rev-parse", "main"]).unwrap();
    assert_ne!(
        goal_tip.stdout, main_tip.stdout,
        "the released gate's ff-merge ran"
    );

    server.shutdown().await;
}

/// **A two-project client resumes both streams across a daemon restart** (the MODIFIED wire-protocol
/// requirement): a client subscribed to two projects' fleets demuxes their independent sequence
/// spaces via the project scope on each `Snapshot`/`Delta`, and after a daemon restart resumes BOTH
/// per-`(project, topic)` cursors with no gap and no duplicate.
#[tokio::test]
async fn a_two_project_client_resumes_both_streams_across_a_restart() {
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot(&fx, dir.path()).await;
    let mut ws = connect(&server).await;

    // Two real projects, each its own repo (independent per-project sequence spaces).
    let repo_a = GitFixture::new().unwrap();
    let repo_b = GitFixture::new().unwrap();
    let wt = dir.path().join("worktrees");
    let (project_a, _ga, _ba) = create_hierarchy(&mut ws, FAKE_CONFIG, repo_a.path(), &wt).await;
    let (project_b, _gb, _bb) = create_hierarchy(&mut ws, FAKE_CONFIG, repo_b.path(), &wt).await;

    // Subscribe to BOTH projects' fleet streams, each with its own cursor, and record the resume
    // heads from the two demuxable Snapshots.
    let mut head_a = orc_protocol::wire::Seq::ZERO;
    let mut head_b = orc_protocol::wire::Seq::ZERO;
    for (p, slot) in [(&project_a, &mut head_a), (&project_b, &mut head_b)] {
        send(
            &mut ws,
            ClientMessage::Subscribe(Subscribe {
                project: p.clone(),
                topic: Topic::Fleet,
                from: None,
            }),
        )
        .await;
        let snap = loop {
            match recv(&mut ws, DEADLINE).await.expect("snapshot") {
                ServerMessage::Snapshot(s) if s.project == *p && s.topic == Topic::Fleet => {
                    break s
                }
                _ => continue,
            }
        };
        *slot = snap.seq;
    }
    assert!(
        head_a.value() > 0 && head_b.value() > 0,
        "each project has its own head"
    );

    server.shutdown().await;

    // ── Restart: a fresh connection resumes EACH project's stream from its own cursor. The durable
    // per-(project, topic) cursor store survives the restart; the two streams stay demuxable. ──
    let server = boot(&fx, dir.path()).await;
    let (mut ws, _) = tokio_tungstenite::connect_async(server.ws_url("test-token"))
        .await
        .unwrap();
    // Subscribe to BOTH projects (each from the start) before draining, so neither project's replay
    // is discarded while awaiting the other's snapshot.
    for p in [&project_a, &project_b] {
        send(
            &mut ws,
            ClientMessage::Subscribe(Subscribe {
                project: p.clone(),
                topic: Topic::Fleet,
                from: Some(orc_protocol::wire::Seq::ZERO),
            }),
        )
        .await;
    }
    // Drain the interleaved Snapshots + Deltas, bucketing by project scope — proving the two streams
    // are demuxable and each resumed from its own durable head with no loss.
    let deadline = Instant::now() + DEADLINE;
    let (mut snap_a, mut snap_b, mut saw_a, mut saw_b) = (false, false, false, false);
    while !(snap_a && snap_b && saw_a && saw_b) && Instant::now() < deadline {
        match recv(&mut ws, deadline.saturating_duration_since(Instant::now())).await {
            Some(ServerMessage::Snapshot(s)) if s.topic == Topic::Fleet => {
                let pre = if s.project == project_a {
                    head_a
                } else {
                    head_b
                };
                assert!(
                    s.seq.value() >= pre.value(),
                    "{}: the durable per-project head survived the restart (no loss)",
                    s.project
                );
                snap_a |= s.project == project_a;
                snap_b |= s.project == project_b;
            }
            Some(ServerMessage::Delta(d)) => {
                assert!(
                    d.project == project_a || d.project == project_b,
                    "every delta is scoped to a subscribed project (demuxable)"
                );
                saw_a |= d.project == project_a;
                saw_b |= d.project == project_b;
            }
            Some(_) => continue,
            None => break,
        }
    }
    assert!(
        snap_a && snap_b,
        "both projects' snapshots resumed, demuxable by scope"
    );
    assert!(
        saw_a && saw_b,
        "both projects' deltas replayed, demuxable by scope"
    );

    server.shutdown().await;
}

// ── Phase 3c: the budget circuit-breaker, end to end on real tmux ─────────────────────────────────────

/// An engineer that receives its brief, burns **\$1.00** of transcript cost (the supervisor classifies
/// it into a `CostObserved`), then idles — far over the project's **\$0.01** cap.
const BUDGET_BURN_SCRIPT: &str = r#"[
    {"step":"await_keys","pattern":"Assignment"},
    {"step":"output","text":"BRIEF-RECEIVED"},
    {"step":"usage","micro_usd":1000000,"tokens":500},
    {"step":"idle"}
]"#;

/// YOLO fake fleet with a tiny per-project budget cap (so a single turn's cost trips it).
const BUDGET_CONFIG: &str =
    "posture = \"yolo\"\n[defaults]\nagent_cmd = \"fake\"\n[budgets]\nproject_cap_usd = 0.01\n";

#[tokio::test]
async fn a_budget_cap_circuit_breaks_dispatch_end_to_end() {
    // Cost rides the transcript substrate → transcripts ON. The engineer's metered spend rolls up,
    // the cost context evaluates it against the cap, and the breach crosses into the fold as one
    // ESCALATION carrying the typed Budget cause — the whole classify→persist→rollup→evaluate→
    // BudgetExceeded→escalation pipeline, proven end to end on real tmux + SQLite.
    let script = set_script("budget", BUDGET_BURN_SCRIPT).await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot_with(&fx, dir.path(), true).await;
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    let (project, goal, _bead) =
        create_hierarchy(&mut ws, BUDGET_CONFIG, repo.path(), &worktrees).await;

    // Dispatch the bead → the engineer spawns, works, and emits its cost turn.
    let outcome = command(
        &mut ws,
        "budget-dispatch",
        CommandKind::Entity(EntityCommand::SetGoalPhase {
            project: project.clone(),
            goal: goal.clone(),
            phase: LifecyclePhase::Dispatch,
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);

    // The cap trips: exactly one ESCALATION with the typed Budget cause, on the project scope.
    let on = await_delta(&mut ws, |e| match e {
        EventKind::ConditionEmitted {
            kind: ConditionKind::Escalation,
            on,
            cause: Some(ConditionCause::Budget),
            ..
        } => Some(on.clone()),
        _ => None,
    })
    .await;
    assert_eq!(
        on,
        EntityRef::Project(project),
        "the budget escalation lands on the project scope (cause=Budget)"
    );

    server.shutdown().await;
}

// ── Phase 3b: the co-planning Architecture Board, end to end on real tmux ─────────────────────────────

/// A board member deliberates in its pane, then idles (the Captain reads its output).
const BOARD_MEMBER_SCRIPT: &str = r#"[{"step":"output","text":"deliberating"},{"step":"idle"}]"#;
/// The Captain (provisioned at goal creation, inhabiting the goal) idles until the board-launch seam
/// prompts its synthesis; on the prompt (it contains `plan.json`) it reads the board, "writes"
/// plan.json (the test stages the file), and signals the plan is ready (NeedsReview).
const CAPTAIN_SYNTH_SCRIPT: &str = r#"[
    {"step":"await_keys","pattern":"plan.json"},
    {"step":"signal","signal":{"type":"worker_signal","signal":"NeedsReview"}},
    {"step":"idle"}
]"#;
/// A Scout investigates, then signals completion — the fold advances Investigate → Plan.
const SCOUT_SCRIPT: &str = r#"[
    {"step":"output","text":"investigating"},
    {"step":"signal","signal":{"type":"worker_signal","signal":"Completed"}},
    {"step":"idle"}
]"#;

#[tokio::test]
async fn the_co_planning_board_presents_a_plan_gate_and_decomposes_on_approval() {
    // The rail provisions the Captain at goal creation (NO hand-launch): a goal created at the
    // rail-start phase launches a Scout + the Captain; the Scout's completion advances Investigate →
    // Plan; the board deliberates and the Captain (prompted by the board-launch seam) synthesizes
    // (signals NeedsReview); the present withholds a durable GateKind::Plan gate; approve-by-version
    // decomposes the plan into real beads — the whole 3b state machine, end to end on real tmux+SQLite.
    let script = set_rail_scripts(
        "board",
        &[
            ("SCOUT", SCOUT_SCRIPT),
            ("BOARDMEMBER", BOARD_MEMBER_SCRIPT),
            ("CAPTAIN", CAPTAIN_SYNTH_SCRIPT),
        ],
    )
    .await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot_with(&fx, dir.path(), true).await;
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    // Interactive posture (FAKE_CONFIG) → the Plan present withholds the gate. Created at Investigate:
    // the fold provisions the Captain + Scout (no hand-launch).
    let (_project, goal) = create_project_and_goal(
        &mut ws,
        FAKE_CONFIG,
        repo.path(),
        &worktrees,
        LifecyclePhase::Investigate,
    )
    .await;

    // Stage the Captain's synthesis output (plan.json) — the fake Captain cannot write files; the edge
    // reads it when the Captain signals. Written now (before the Scout's completion drives the rail to
    // Plan), so it is on disk by the time the Captain is prompted and signals.
    let plan = Plan {
        version: 0, // the fold overwrites to its authoritative version
        mode: PlanMode::Draft,
        beads: vec![PlannedBead {
            key: "a".into(),
            title: "decomposed bead A".into(),
            description: "do A".into(),
            acceptance_criteria: "A is done".into(),
            depends_on: vec![],
        }],
        decision_points: vec![],
    };
    let plan_dir = repo.path().join(".orc").join("goals").join(goal.as_str());
    std::fs::create_dir_all(&plan_dir).unwrap();
    std::fs::write(
        plan_dir.join("plan.json"),
        serde_json::to_string(&plan).unwrap(),
    )
    .unwrap();

    // The Scout's completion advances Investigate → Plan, the board roster launches, and the Captain
    // (auto-provisioned, prompted by the board-launch seam) synthesizes.
    await_delta(&mut ws, |e| match e {
        EventKind::AgentSpawned {
            role: AgentRole::BoardMember,
            ..
        } => Some(()),
        _ => None,
    })
    .await;

    // The present: a durable GateKind::Plan gate is withheld, surfacing PLAN_REVIEW.
    await_delta(&mut ws, |e| match e {
        EventKind::GateWithheld {
            kind: GateKind::Plan,
            ..
        } => Some(()),
        _ => None,
    })
    .await;
    await_delta(&mut ws, |e| match e {
        EventKind::ConditionEmitted {
            kind: ConditionKind::PlanReview,
            ..
        } => Some(()),
        _ => None,
    })
    .await;

    // Approve the synthesized version → release the gate + decompose into real beads.
    let outcome = command(
        &mut ws,
        "approve-plan",
        CommandKind::AgentControl(AgentCommand::Approve {
            on: EntityRef::Goal(goal.clone()),
            plan_version: Some(1),
        }),
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Applied);
    await_delta(&mut ws, |e| match e {
        EventKind::GateReleased {
            kind: GateKind::Plan,
            ..
        } => Some(()),
        _ => None,
    })
    .await;
    // The plan's bead is materialized with its REAL detail (not the empty-acceptance fold helper).
    let acceptance = await_delta(&mut ws, |e| match e {
        EventKind::BeadCreated {
            title,
            acceptance_criteria,
            ..
        } if title == "decomposed bead A" => Some(acceptance_criteria.clone()),
        _ => None,
    })
    .await;
    assert_eq!(
        acceptance, "A is done",
        "the decomposed bead carries the plan's real acceptance criteria"
    );

    server.shutdown().await;
}

/// **The true golden path** (this change's milestone): a single `CreateGoal` runs the WHOLE rail
/// autonomously from the **rail-start phase** — `Investigate → Plan → Decompose → Dispatch → … →
/// Deliver` — with **no hand-launched Captain** and **no hardcoded downstream `phase:`**. The fold
/// provisions the Captain + Scout at creation; the Scout's completion advances Investigate → Plan; the
/// board deliberates and the auto-provisioned Captain synthesizes (prompted by the board-launch seam,
/// its synthesis brief carrying the routed `bead_creation` hook); YOLO + involve-never proceeds to
/// decompose + dispatch; the engineer works → dev review → Approved → ff-merge → Done; and delivery,
/// driven by the **Captain** run (`goal.run`, bound by role), completes the goal. Real tmux+git+SQLite.
#[tokio::test]
async fn a_single_create_goal_runs_the_whole_rail_with_a_self_provisioned_captain() {
    let script = set_rail_scripts(
        "golden",
        &[
            ("SCOUT", SCOUT_SCRIPT),
            ("BOARDMEMBER", BOARD_MEMBER_SCRIPT),
            ("CAPTAIN", CAPTAIN_SYNTH_SCRIPT),
            ("ENGINEER", NEEDS_REVIEW_SCRIPT),
            ("REVIEWER", APPROVED_REVIEWER_SCRIPT),
        ],
    )
    .await;
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let server = boot_with(&fx, dir.path(), true).await;
    drop(script);
    let mut ws = connect(&server).await;

    let repo = GitFixture::new().unwrap();
    let worktrees = dir.path().join("worktrees");
    // YOLO + every involve gate opted out → the rail self-drives with zero human input. The
    // `bead_creation` hook routes to the Captain's synthesis brief (its only consumer).
    let golden_config = concat!(
        "posture = \"yolo\"\n",
        "[defaults]\nagent_cmd = \"fake\"\n",
        "[planning.goal]\n",
        "bead_creation_instructions = \"one bead per endpoint\"\n",
        "when_to_involve_user_in_plan = \"never\"\n",
        "[delivery.goal]\n",
        "on_completion_instructions = \"announce completion to the user\"\n",
        "when_to_involve_user_in_delivery = \"never\"\n",
    );
    // Created at the rail-start phase — the fold provisions the Captain + Scout (NO hand-launch).
    let (_project, goal) = create_project_and_goal(
        &mut ws,
        golden_config,
        repo.path(),
        &worktrees,
        LifecyclePhase::Investigate,
    )
    .await;

    // Stage the Captain's synthesis output (the fake Captain cannot write files; the edge reads it).
    let plan = Plan {
        version: 0,
        mode: PlanMode::Draft,
        beads: vec![PlannedBead {
            key: "a".into(),
            title: "decomposed bead A".into(),
            description: "do A".into(),
            acceptance_criteria: "A is done".into(),
            depends_on: vec![],
        }],
        decision_points: vec![],
    };
    let plan_dir = repo.path().join(".orc").join("goals").join(goal.as_str());
    std::fs::create_dir_all(&plan_dir).unwrap();
    std::fs::write(
        plan_dir.join("plan.json"),
        serde_json::to_string(&plan).unwrap(),
    )
    .unwrap();

    // Investigate → Plan: the Scout's completion advances the rail (NO hardcoded phase).
    await_delta(&mut ws, |e| match e {
        EventKind::GoalPhaseSet { goal: g, phase } if *g == goal => {
            (*phase == LifecyclePhase::Plan).then_some(())
        }
        _ => None,
    })
    .await;
    // The routed `bead_creation` hook reaches the Captain's synthesis brief (its only consumer).
    assert!(
        wait_until(|| pane_contains(&fx, "one bead per endpoint"), DEADLINE),
        "the bead_creation hook reaches the Captain's synthesis brief"
    );

    // The board synthesizes + YOLO decomposes the plan into a real bead (authored from plan.json).
    let bead = await_delta(&mut ws, |e| match e {
        EventKind::BeadCreated { bead, title, .. } if title == "decomposed bead A" => {
            Some(bead.clone())
        }
        _ => None,
    })
    .await;

    // Dispatch → the engineer spawns on the decomposed bead, works → NeedsReview → reviewer Approved
    // → ff-merge → Done — the rail self-driven from Plan with no hardcoded phase.
    await_delta(&mut ws, |e| match e {
        EventKind::BeadStatusSet { bead: b, status } if *b == bead => {
            (status.kind() == DomainStatusKind::Done).then_some(())
        }
        _ => None,
    })
    .await;

    // All beads Done → Deliver (no goal review configured); delivery is driven by the **Captain** run
    // (goal.run bound by role at synthesis) and completes the goal: GOAL_COMPLETE.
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

    server.shutdown().await;
}
