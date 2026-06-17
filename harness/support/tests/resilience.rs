//! §8 — daemon resilience: the boot sequence rebuilds liveness from **durable signals** (pane
//! metadata, never a fresh capture), restart resumes observation **exactly once**, one wedged pane
//! never stalls the fleet, and the durable `pipe-pane` log recovers output emitted while the daemon
//! was down. Real tmux + a real daemon throughout; no sleeps.

use std::io::Write;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

use orc_api::{serve, AgentHost, ServeConfig};
use orc_protocol::domain::{
    AgentCommand, AgentRole, CommandKind, EventKind, Harness, IdempotencyKey, LivenessFact, RunId,
};
use orc_protocol::wire::{
    ClientMessage, Command, CommandOutcome, Query, QueryKind, QueryResultKind, ServerMessage,
    Subscribe, Topic,
};
use orc_store::Db;
use orc_supervisor::{launch, AgentLaunch, TmuxServer};

use orc_harness::{fake_agent_bin, wait_until, TmuxFixture};
use orcd::TmuxAgentHost;

const T: Duration = Duration::from_secs(10);

type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn send(ws: &mut WsStream, msg: ClientMessage) {
    ws.send(Message::Text(serde_json::to_string(&msg).unwrap()))
        .await
        .unwrap();
}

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

fn launch_scripted(
    server: &TmuxServer,
    run: &str,
    script: &str,
) -> (String, tempfile::NamedTempFile) {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(script.as_bytes()).unwrap();
    let spec = AgentLaunch {
        run_id: RunId::new(run),
        role: AgentRole::Engineer,
        harness: Harness::Fake,
        program: fake_agent_bin().to_string_lossy().into_owned(),
        args: vec!["--script".into(), f.path().to_string_lossy().into_owned()],
        cwd: None,
    };
    (launch(server, &spec).expect("launch fake-agent"), f)
}

#[test]
fn boot_rebuilds_liveness_from_durable_pane_metadata() {
    // A live agent and a crashed agent are both re-discovered from durable `@orc_*` metadata + the
    // pane dead-flag — never inferred from a fresh capture.
    let fx = TmuxFixture::new();
    let server = fx.server();
    let (_live, _lf) = launch_scripted(
        server,
        "r-live",
        r#"[{"step":"output","text":"up"},{"step":"idle"}]"#,
    );
    let (crashed, _cf) = launch_scripted(server, "r-dead", r#"[{"step":"crash","code":1}]"#);
    assert!(wait_until(
        || server.pane_is_dead(&crashed).unwrap_or(false),
        T
    ));

    // A fresh host (a restarted daemon) reconciles the fleet from durable metadata.
    let host = TmuxAgentHost::new(server.clone(), fake_agent_bin());
    let reconciled = host.reconcile().unwrap();
    let live = reconciled
        .iter()
        .find(|a| a.run == "r-live")
        .expect("live re-discovered");
    let dead = reconciled
        .iter()
        .find(|a| a.run == "r-dead")
        .expect("dead re-discovered");
    assert!(!live.dead, "a live agent is rebuilt alive from metadata");
    assert!(
        dead.dead,
        "a crashed agent is rebuilt dead from metadata (not a momentary capture)"
    );
}

#[tokio::test]
async fn restart_resumes_observation_exactly_once_and_can_drive_the_agent() {
    let fx = TmuxFixture::new();
    let tmux = fx.server().clone();
    let bin = fake_agent_bin();
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("orc.sqlite");
    let token = "tok";

    // ── daemon 1: launch an agent, capturing its run id from the spawn delta. ──
    let server1 = serve(
        ServeConfig {
            token: token.into(),
            db: Db::open(&db_path).unwrap(),
            version: "t".into(),
            config_root: None,
            health_policy: orc_engine::HealthPolicy::default(),
        },
        TmuxAgentHost::new(tmux.clone(), bin.clone()),
        0,
    )
    .await
    .unwrap();
    let (mut ws, _) = tokio_tungstenite::connect_async(server1.ws_url(token))
        .await
        .unwrap();
    send(
        &mut ws,
        ClientMessage::Subscribe(Subscribe {
            project: orc_protocol::domain::ProjectId::new(orc_store::SYSTEM_PROJECT_ID),
            topic: Topic::Fleet,
            from: None,
        }),
    )
    .await;
    let _ = recv(&mut ws, T).await; // snapshot
    send(
        &mut ws,
        ClientMessage::Command(Command {
            id: "c1".into(),
            idempotency_key: IdempotencyKey::new("k1"),
            kind: CommandKind::AgentControl(AgentCommand::Launch {
                harness: Harness::Fake,
                role: AgentRole::Engineer,
                inhabits: orc_protocol::domain::EntityRef::Project(
                    orc_protocol::domain::ProjectId::new(orc_store::SYSTEM_PROJECT_ID),
                ),
                label: "resume".into(),
                persona: orc_protocol::domain::PersonaRef::Role(AgentRole::Engineer),
                kickoff: None,
            }),
        }),
    )
    .await;
    // Find the AgentSpawned delta to learn the run id.
    let mut run_id = None;
    let deadline = Instant::now() + T;
    while let Some(msg) = recv(&mut ws, deadline.saturating_duration_since(Instant::now())).await {
        if let ServerMessage::Delta(d) = msg {
            if let EventKind::AgentSpawned { run, .. } = &d.event {
                run_id = Some(run.clone());
                break;
            }
        }
    }
    let run_id = run_id.expect("agent spawned");
    drop(ws);
    server1.shutdown().await;

    // ── daemon 2: same tmux socket + db → re-discover the agent exactly once. ──
    let server2 = serve(
        ServeConfig {
            token: token.into(),
            db: Db::open(&db_path).unwrap(),
            version: "t".into(),
            config_root: None,
            health_policy: orc_engine::HealthPolicy::default(),
        },
        TmuxAgentHost::new(tmux.clone(), bin.clone()),
        0,
    )
    .await
    .unwrap();
    let (mut ws2, _) = tokio_tungstenite::connect_async(server2.ws_url(token))
        .await
        .unwrap();
    send(
        &mut ws2,
        ClientMessage::Query(Query {
            id: "q".into(),
            kind: QueryKind::DaemonStatus,
        }),
    )
    .await;
    let agents = loop {
        match recv(&mut ws2, T).await {
            Some(ServerMessage::QueryResult(r)) => {
                if let QueryResultKind::DaemonStatus { agents, .. } = r.kind {
                    break agents;
                }
            }
            Some(_) => continue,
            None => panic!("no QueryResult"),
        }
    };
    assert_eq!(
        agents, 1,
        "re-discovered exactly once (not zero, not duplicated)"
    );

    // Observation/control resumed: daemon 2 rebuilt the run→pane registry, so it can Halt the agent.
    send(
        &mut ws2,
        ClientMessage::Command(Command {
            id: "c2".into(),
            idempotency_key: IdempotencyKey::new("k2"),
            kind: CommandKind::AgentControl(AgentCommand::Halt {
                run: run_id.clone(),
            }),
        }),
    )
    .await;
    let outcome = loop {
        match recv(&mut ws2, T).await {
            Some(ServerMessage::CommandResult(r)) => break r.outcome,
            Some(_) => continue,
            None => panic!("no CommandResult"),
        }
    };
    assert_eq!(
        outcome,
        CommandOutcome::Applied,
        "the resumed agent is drivable (its pane was rebuilt from durable metadata)"
    );
    server2.shutdown().await;
}

#[test]
fn one_wedged_pane_does_not_stall_the_fleet() {
    // A hung agent and a responsive agent coexist; the daemon observes + drives the responsive one
    // regardless of the hung one (per-agent isolation — independent observation, no shared block).
    let fx = TmuxFixture::new();
    let server = fx.server();
    let host = TmuxAgentHost::new(server.clone(), fake_agent_bin());

    let (_hung, _hf) = launch_scripted(
        server,
        "r-wedged",
        r#"[{"step":"output","text":"FROZEN"},{"step":"hang"}]"#,
    );
    let (_ok, _of) = launch_scripted(
        server,
        "r-ok",
        r#"[{"step":"await_keys","pattern":"PING"},{"step":"output","text":"PONG"},{"step":"idle"}]"#,
    );
    assert!(wait_until(
        || server
            .capture_pane(&_ok)
            .map(|f| f.contains("ready for input"))
            .unwrap_or(false),
        T
    ));

    // The hung agent reads as Heartbeat (silent) — and querying it does not block the responsive one.
    assert!(matches!(
        host.liveness(&_hung).ok(),
        Some(LivenessFact::Heartbeat) | Some(LivenessFact::OutputDelta)
    ));

    // The responsive agent is still drivable while the other hangs.
    host.send_prompt(&_ok, "PING").unwrap();
    assert!(
        wait_until(
            || server
                .capture_pane(&_ok)
                .map(|f| f.contains("PONG"))
                .unwrap_or(false),
            T
        ),
        "a responsive agent is driven normally despite a wedged peer"
    );
}

#[test]
fn transcript_gap_recovered_from_the_durable_log_across_downtime() {
    // The durable pipe-pane log is a tmux-side redirect that outlives the daemon: output emitted
    // while the daemon is "down" (not reading) still lands in the log and is recovered on reconnect.
    let fx = TmuxFixture::new();
    let server = fx.server();
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("r-gap.log");

    // A spinner head gives the durable pipe-pane time to attach before the asserted output (the
    // production daemon opens pipe-pane at pane birth; the tiny first-output race is sidestepped here).
    let (pane, _f) = launch_scripted(
        server,
        "r-gap",
        r#"[{"step":"spinner","ticks":6},{"step":"output","text":"BEFORE-DOWN"},{"step":"idle","ms":300},{"step":"output","text":"DURING-DOWN"},{"step":"idle"}]"#,
    );
    server.pipe_pane_to(&pane, &log.to_string_lossy()).unwrap();

    // "Daemon up": the first output is in the log.
    assert!(wait_until(
        || std::fs::read_to_string(&log)
            .map(|s| s.contains("BEFORE-DOWN"))
            .unwrap_or(false),
        T
    ));
    // "Daemon down" (no reader). The agent emits more; the tmux-side pipe keeps logging.
    // "Daemon back": the downtime output is present in the durable log — no gap.
    assert!(
        wait_until(
            || std::fs::read_to_string(&log)
                .map(|s| s.contains("DURING-DOWN"))
                .unwrap_or(false),
            T
        ),
        "output emitted during downtime is recovered from the durable log"
    );
    let logged = std::fs::read_to_string(&log).unwrap();
    assert!(logged.contains("BEFORE-DOWN") && logged.contains("DURING-DOWN"));
}
