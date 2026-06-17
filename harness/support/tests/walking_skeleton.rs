//! §6.1–6.3 — the walking skeleton at the integration level: real tmux, real `fake-agent`, a real
//! WS round-trip and stream, and a real daemon restart that re-discovers the fleet from pane
//! metadata. The browser e2e (§6.4) is a thin cap over this.

use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

use orc_api::{serve, ServeConfig};
use orc_harness::{fake_agent_bin, TmuxFixture};
use orc_protocol::domain::{
    AgentCommand, AgentRole, CommandKind, EventKind, Harness, IdempotencyKey,
};
use orc_protocol::wire::{
    ClientMessage, Command, CommandOutcome, Query, QueryKind, QueryResultKind, ServerMessage,
    Subscribe, Topic,
};
use orc_store::Db;
use orcd::TmuxAgentHost;

type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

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

async fn recv_command_result(ws: &mut WsStream) -> CommandOutcome {
    let deadline = Instant::now() + Duration::from_secs(5);
    while let Some(msg) = recv(ws, deadline.saturating_duration_since(Instant::now())).await {
        if let ServerMessage::CommandResult(r) = msg {
            return r.outcome;
        }
    }
    panic!("no CommandResult received");
}

fn ping(id: &str, key: &str) -> ClientMessage {
    ClientMessage::Command(Command {
        id: id.into(),
        idempotency_key: IdempotencyKey::new(key),
        kind: CommandKind::AgentControl(AgentCommand::Ping { nonce: "n".into() }),
    })
}

#[tokio::test]
async fn walking_skeleton_round_trips_streams_and_survives_restart() {
    let fx = TmuxFixture::new();
    let tmux = fx.server().clone();
    let bin = fake_agent_bin();
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("orc.sqlite");
    let token = "test-token";

    // ── Boot the daemon (migrate → reconcile empty fleet → resume), bind an ephemeral port. ──
    let server = serve(
        ServeConfig {
            token: token.into(),
            db: Db::open(&db_path).unwrap(),
            version: "test".into(),
            config_root: None,
            health_policy: orc_engine::HealthPolicy::default(),
        },
        TmuxAgentHost::new(tmux.clone(), bin.clone()).with_logs_dir(Some(dir.path().join("logs"))),
        0,
    )
    .await
    .unwrap();

    // ── Auth: a non-localhost-token connection is rejected at the handshake. ──
    let bad = format!("ws://{}/ws?token=wrong", server.addr);
    assert!(
        tokio_tungstenite::connect_async(bad).await.is_err(),
        "bad token must be rejected"
    );

    // ── Connect, subscribe → snapshot. ──
    let (mut ws, _) = tokio_tungstenite::connect_async(server.ws_url(token))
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
    let snap = recv(&mut ws, Duration::from_secs(5))
        .await
        .expect("snapshot");
    assert!(matches!(snap, ServerMessage::Snapshot(_)), "got {snap:?}");

    // ── Idempotent command round-trip: same key applies once, replays as Duplicate. ──
    send(&mut ws, ping("c1", "k1")).await;
    assert_eq!(recv_command_result(&mut ws).await, CommandOutcome::Applied);
    send(&mut ws, ping("c2", "k1")).await;
    assert_eq!(
        recv_command_result(&mut ws).await,
        CommandOutcome::Duplicate
    );

    // ── Launch a fake-agent in tmux; its streamed output reaches the subscriber. ──
    send(
        &mut ws,
        ClientMessage::Command(Command {
            id: "c3".into(),
            idempotency_key: IdempotencyKey::new("k2"),
            kind: CommandKind::AgentControl(AgentCommand::Launch {
                harness: Harness::Fake,
                role: AgentRole::Engineer,
                inhabits: orc_protocol::domain::EntityRef::Project(
                    orc_protocol::domain::ProjectId::new(orc_store::SYSTEM_PROJECT_ID),
                ),
                label: "wsk".into(),
                persona: orc_protocol::domain::PersonaRef::Role(AgentRole::Engineer),
                kickoff: None,
            }),
        }),
    )
    .await;
    // (CommandResult Applied + a stream of Deltas interleave.)
    let mut saw_output = false;
    let deadline = Instant::now() + Duration::from_secs(10);
    while let Some(msg) = recv(&mut ws, deadline.saturating_duration_since(Instant::now())).await {
        if let ServerMessage::Delta(d) = msg {
            if let EventKind::AgentOutput { bytes, .. } = &d.event {
                // The stream is now the raw `pipe-pane` byte tail (SGR/CSI intact). The fake's
                // spinner/"done thinking" output reaches the subscriber — proof the live stream flows
                // (the very first line can race the pipe-pane setup, so we key off later output).
                if bytes.as_str().contains("thinking") || bytes.as_str().contains("done") {
                    saw_output = true;
                    break;
                }
            }
        }
    }
    assert!(
        saw_output,
        "the fake-agent's streamed output should reach the subscriber"
    );

    drop(ws);
    server.shutdown().await;

    // ── Restart: a new daemon on the same tmux socket re-discovers the live fake-agent (once). ──
    let server2 = serve(
        ServeConfig {
            token: token.into(),
            db: Db::open(&db_path).unwrap(),
            version: "test".into(),
            config_root: None,
            health_policy: orc_engine::HealthPolicy::default(),
        },
        TmuxAgentHost::new(tmux.clone(), bin.clone()).with_logs_dir(Some(dir.path().join("logs"))),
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
            id: "q1".into(),
            kind: QueryKind::DaemonStatus,
        }),
    )
    .await;
    let agents = loop {
        match recv(&mut ws2, Duration::from_secs(5)).await {
            Some(ServerMessage::QueryResult(r)) => {
                if let QueryResultKind::DaemonStatus { agents, .. } = r.kind {
                    break agents;
                }
            }
            Some(_) => continue,
            None => panic!("no QueryResult"),
        }
    };
    assert!(
        agents >= 1,
        "restart re-discovered the running agent from pane metadata"
    );
    server2.shutdown().await;
}
