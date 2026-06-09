//! §4.3 — wire round-trip + `never`-default serialization tests.
//!
//! Every message kind round-trips (serialize → deserialize → equal), and unknown discriminants are
//! rejected rather than silently folded into a default arm (the cross-wire `never`-default property).

use orc_protocol::domain::{CommandKind, EventKind, IdempotencyKey, RunId, RunState};
use orc_protocol::wire::{
    ClientMessage, Command, CommandOutcome, CommandResult, Delta, Query, QueryKind, Seq,
    ServerMessage, Snapshot, Subscribe, Topic, Unsubscribe, WireError,
};

fn client_messages() -> Vec<ClientMessage> {
    vec![
        ClientMessage::Command(Command {
            id: "c1".into(),
            idempotency_key: IdempotencyKey::new("k1"),
            kind: CommandKind::Ping { nonce: "n".into() },
        }),
        ClientMessage::Query(Query {
            id: "q1".into(),
            kind: QueryKind::DaemonStatus,
        }),
        ClientMessage::Subscribe(Subscribe {
            topic: Topic::AgentStream {
                run: RunId::new("r1"),
            },
            from: Some(Seq(7)),
        }),
        ClientMessage::Unsubscribe(Unsubscribe {
            topic: Topic::Fleet,
        }),
    ]
}

fn server_messages() -> Vec<ServerMessage> {
    vec![
        ServerMessage::CommandResult(CommandResult {
            id: "c1".into(),
            outcome: CommandOutcome::Applied,
        }),
        ServerMessage::CommandResult(CommandResult {
            id: "c2".into(),
            outcome: CommandOutcome::Duplicate,
        }),
        ServerMessage::Snapshot(Snapshot {
            topic: Topic::Fleet,
            seq: Seq::ZERO,
        }),
        ServerMessage::Delta(Delta {
            topic: Topic::AgentStream {
                run: RunId::new("r1"),
            },
            seq: Seq(1),
            event: EventKind::AgentOutput {
                run: RunId::new("r1"),
                chunk: "hi".into(),
            },
        }),
        ServerMessage::Delta(Delta {
            topic: Topic::Fleet,
            seq: Seq(2),
            event: EventKind::AgentRunStateChanged {
                run: RunId::new("r1"),
                run_state: RunState::Working,
            },
        }),
        ServerMessage::Error(WireError::Unauthorized),
        ServerMessage::Error(WireError::BadRequest {
            detail: "nope".into(),
        }),
    ]
}

#[test]
fn every_client_message_round_trips() {
    for m in client_messages() {
        let json = serde_json::to_string(&m).unwrap();
        let back: ClientMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(m, back, "round-trip failed for {json}");
    }
}

#[test]
fn every_server_message_round_trips() {
    for m in server_messages() {
        let json = serde_json::to_string(&m).unwrap();
        let back: ServerMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(m, back, "round-trip failed for {json}");
    }
}

#[test]
fn envelopes_are_adjacently_tagged_on_type() {
    let m = ClientMessage::Query(Query {
        id: "q".into(),
        kind: QueryKind::DaemonStatus,
    });
    let json = serde_json::to_string(&m).unwrap();
    assert!(json.contains(r#""type":"Query""#));
    assert!(json.contains(r#""data":"#));
}

#[test]
fn unknown_message_type_never_defaults() {
    // An unknown envelope tag must be an error, not a silent default.
    assert!(serde_json::from_str::<ClientMessage>(r#"{"type":"Telepathy","data":{}}"#).is_err());
    assert!(serde_json::from_str::<ServerMessage>(r#"{"type":"Telepathy","data":{}}"#).is_err());
    // Unknown nested discriminants too.
    assert!(serde_json::from_str::<CommandOutcome>(r#"{"outcome":"Maybe"}"#).is_err());
    assert!(serde_json::from_str::<WireError>(r#"{"error":"Teapot"}"#).is_err());
}

#[test]
fn resume_cursor_is_a_plain_number_on_the_wire() {
    // Seq must serialize as a JSON number (no bigint precision hazard across the wire).
    assert_eq!(serde_json::to_string(&Seq(42)).unwrap(), "42");
}
