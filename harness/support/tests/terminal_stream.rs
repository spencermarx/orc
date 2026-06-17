//! BF-4 — the **raw terminal stream** at the integration level: real tmux, real `pipe-pane`, real
//! `fake-agent`. The agent emits SGR-color + alt-screen + multibyte glyphs into its pane; the daemon
//! tails the durable `<run>.log` (byte offset + partial-UTF-8 carry buffer) and broadcasts the raw
//! bytes on `Topic::AgentStream`. We assert the concatenated `AgentOutput.bytes` is **byte-exact**
//! against `<run>.log`, every chunk is valid UTF-8, SGR/CSI is intact (proving the old normalized
//! capture-pane snapshot broadcast is gone), and the multibyte glyph straddling a tail-read boundary
//! is never mangled — while `classify_capture` keeps observing liveness off capture-pane independently.

use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

use orc_api::{serve, ServeConfig};
use orc_harness::{fake_agent_bin, TmuxFixture};
use orc_protocol::domain::{
    AgentCommand, AgentRole, CommandKind, EntityRef, EventKind, Harness, IdempotencyKey,
    PersonaRef, ProjectId,
};
use orc_protocol::wire::{ClientMessage, Command, ServerMessage, Subscribe, Topic};
use orc_store::{Db, SYSTEM_PROJECT_ID};
use orcd::TmuxAgentHost;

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

#[tokio::test]
async fn the_raw_terminal_stream_is_byte_exact_sgr_intact_and_utf8_safe() {
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let logs = dir.path().join("logs");
    let db_path = dir.path().join("orc.sqlite");
    let token = "test-token";

    let server = serve(
        ServeConfig {
            token: token.into(),
            db: Db::open(&db_path).unwrap(),
            version: "test".into(),
            config_root: None,
            health_policy: orc_engine::HealthPolicy::default(),
        },
        TmuxAgentHost::new(fx.server().clone(), fake_agent_bin()).with_logs_dir(Some(logs.clone())),
        0,
    )
    .await
    .unwrap();

    let (mut ws, _) = tokio_tungstenite::connect_async(server.ws_url(token))
        .await
        .unwrap();
    // Subscribe to Fleet (to learn the run id) — the hub fans out AgentStream deltas to the conn too.
    send(
        &mut ws,
        ClientMessage::Subscribe(Subscribe {
            project: ProjectId::new(SYSTEM_PROJECT_ID),
            topic: Topic::Fleet,
            from: None,
        }),
    )
    .await;
    let _ = recv(&mut ws, Duration::from_secs(5)).await; // snapshot

    // Launch a bare fleet fake agent (its default script emits the SGR banner, spinner, "done thinking").
    send(
        &mut ws,
        ClientMessage::Command(Command {
            id: "c1".into(),
            idempotency_key: IdempotencyKey::new("k1"),
            kind: CommandKind::AgentControl(AgentCommand::Launch {
                harness: Harness::Fake,
                role: AgentRole::Engineer,
                inhabits: EntityRef::Project(ProjectId::new(SYSTEM_PROJECT_ID)),
                label: "stream".into(),
                persona: PersonaRef::Role(AgentRole::Engineer),
                kickoff: None,
            }),
        }),
    )
    .await;

    // Learn the run id from AgentSpawned, and subscribe to its raw terminal stream.
    let deadline = Instant::now() + Duration::from_secs(10);
    let run = loop {
        match recv(&mut ws, deadline.saturating_duration_since(Instant::now())).await {
            Some(ServerMessage::Delta(d)) => {
                if let EventKind::AgentSpawned { run, .. } = &d.event {
                    break run.clone();
                }
            }
            Some(_) => continue,
            None => panic!("never saw AgentSpawned"),
        }
    };
    send(
        &mut ws,
        ClientMessage::Subscribe(Subscribe {
            project: ProjectId::new(SYSTEM_PROJECT_ID),
            topic: Topic::AgentStream { run: run.clone() },
            from: None,
        }),
    )
    .await;

    // Accumulate the raw stream + observe liveness; converge when the stream is byte-exact with the
    // settled durable log (the agent idles after "done thinking", so the log stops growing).
    let log_file = logs.join(format!("{}.log", run.as_str()));
    let mut streamed = String::new();
    let mut byte_exact = false;
    let overall = Instant::now() + Duration::from_secs(15);
    while Instant::now() < overall {
        if let Some(ServerMessage::Delta(d)) = recv(&mut ws, Duration::from_millis(500)).await {
            if let EventKind::AgentOutput { bytes, run: r } = &d.event {
                if *r == run {
                    streamed.push_str(bytes.as_str());
                }
            }
        }
        // Converge: the stream has drained the settled log byte-for-byte (the agent idles after
        // "done thinking", so the durable log stops growing and the tail catches up exactly).
        if let Ok(log_bytes) = std::fs::read(&log_file) {
            if !log_bytes.is_empty()
                && streamed.as_bytes() == log_bytes.as_slice()
                && streamed.contains("done thinking")
            {
                byte_exact = true;
                break;
            }
        }
    }

    // `classify_capture` reads capture-pane while this tail reads the durable log — two independent
    // readers (channel independence is exercised by the liveness suite); here we lock the byte tail.
    assert!(
        byte_exact,
        "the concatenated stream must be byte-exact vs <run>.log"
    );
    // The stream is the RAW VT byte tail: the SGR-colored spinner + CSI clears are present (the old
    // normalized capture-pane snapshot broadcast — which strips escapes — is gone). The very first
    // alt-screen/banner bytes race the pipe-pane attach, so we key off post-birth output.
    assert!(
        streamed.contains("\u{1b}[33m"),
        "SGR color present (raw, not normalized)"
    );
    assert!(streamed.contains("\u{1b}["), "CSI escapes intact");
    // A multibyte glyph straddling a tail-read boundary survives intact (valid UTF-8 by construction —
    // `streamed` is a String built only from valid-UTF-8 chunks).
    assert!(
        streamed.contains('⠙') || streamed.contains('…') || streamed.contains('┌'),
        "multibyte glyphs intact"
    );

    server.shutdown().await;
}
