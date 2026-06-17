//! §4.3 — wire round-trip + `never`-default serialization tests.
//!
//! Every message kind round-trips (serialize → deserialize → equal), and unknown discriminants are
//! rejected rather than silently folded into a default arm (the cross-wire `never`-default property).

use orc_protocol::domain::{
    AgentCommand, AgentRole, AwaitingDetail, CommandKind, CorrelationId, EntityCommand, EventKind,
    Harness, IdempotencyKey, MenuOption, ProjectId, PromptAnswer, RunId, RunState, TerminalBytes,
};
use orc_protocol::wire::{
    ActivityRow, ClientMessage, Command, CommandOutcome, CommandResult, Delta, Query, QueryKind,
    QueryResult, QueryResultKind, Seq, ServerMessage, Snapshot, Subscribe, Topic, Unsubscribe,
    WireError,
};

fn client_messages() -> Vec<ClientMessage> {
    vec![
        ClientMessage::Command(Command {
            id: "c1".into(),
            idempotency_key: IdempotencyKey::new("k1"),
            kind: CommandKind::AgentControl(AgentCommand::Ping { nonce: "n".into() }),
        }),
        ClientMessage::Command(Command {
            id: "c2".into(),
            idempotency_key: IdempotencyKey::new("k2"),
            kind: CommandKind::AgentControl(AgentCommand::Launch {
                harness: Harness::Claude,
                role: AgentRole::Engineer,
                inhabits: orc_protocol::domain::EntityRef::Bead(orc_protocol::domain::BeadId::new(
                    "b1",
                )),
                label: "build".into(),
                persona: orc_protocol::domain::PersonaRef::Role(AgentRole::Engineer),
                kickoff: None,
            }),
        }),
        ClientMessage::Command(Command {
            id: "c3".into(),
            idempotency_key: IdempotencyKey::new("k3"),
            kind: CommandKind::AgentControl(AgentCommand::SendPrompt {
                run: RunId::new("r1"),
                text: "go".into(),
            }),
        }),
        ClientMessage::Command(Command {
            id: "c4".into(),
            idempotency_key: IdempotencyKey::new("k4"),
            kind: CommandKind::AgentControl(AgentCommand::AnswerPrompt {
                run: RunId::new("r1"),
                answer: PromptAnswer::Choice { index: 1 },
            }),
        }),
        ClientMessage::Command(Command {
            id: "c5".into(),
            idempotency_key: IdempotencyKey::new("k5"),
            kind: CommandKind::AgentControl(AgentCommand::Halt {
                run: RunId::new("r1"),
            }),
        }),
        ClientMessage::Command(Command {
            id: "c6".into(),
            idempotency_key: IdempotencyKey::new("k6"),
            kind: CommandKind::AgentControl(AgentCommand::Approve {
                on: orc_protocol::domain::EntityRef::Bead(orc_protocol::domain::BeadId::new("b1")),
                plan_version: None,
            }),
        }),
        ClientMessage::Command(Command {
            id: "c7".into(),
            idempotency_key: IdempotencyKey::new("k7"),
            kind: CommandKind::AgentControl(AgentCommand::ProvideAnswer {
                on: orc_protocol::domain::EntityRef::Bead(orc_protocol::domain::BeadId::new("b1")),
                text: "use postgres".into(),
            }),
        }),
        ClientMessage::Command(Command {
            id: "c8".into(),
            idempotency_key: IdempotencyKey::new("k8"),
            kind: CommandKind::Entity(EntityCommand::CreateBead {
                project: orc_protocol::domain::ProjectId::new("p1"),
                goal: orc_protocol::domain::GoalId::new("g1"),
                title: "wire it up".into(),
                description: "wire the seam".into(),
                acceptance_criteria: "it spawns".into(),
            }),
        }),
        ClientMessage::Query(Query {
            id: "q1".into(),
            kind: QueryKind::DaemonStatus,
        }),
        ClientMessage::Query(Query {
            id: "q2".into(),
            kind: QueryKind::Inbox {
                project: orc_protocol::domain::ProjectId::new("p1"),
            },
        }),
        ClientMessage::Query(Query {
            id: "q3".into(),
            kind: QueryKind::Beads {
                goal: orc_protocol::domain::GoalId::new("g1"),
            },
        }),
        ClientMessage::Query(Query {
            id: "q4".into(),
            kind: QueryKind::RecentActivity {
                project: ProjectId::new("p1"),
                limit: 200,
            },
        }),
        ClientMessage::Subscribe(Subscribe {
            project: ProjectId::new("p1"),
            topic: Topic::AgentStream {
                run: RunId::new("r1"),
            },
            from: Some(Seq(7)),
        }),
        ClientMessage::Unsubscribe(Unsubscribe {
            project: ProjectId::new("p1"),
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
            project: ProjectId::new("p1"),
            topic: Topic::Fleet,
            seq: Seq::ZERO,
        }),
        ServerMessage::Delta(Delta {
            project: ProjectId::new("p1"),
            topic: Topic::AgentStream {
                run: RunId::new("r1"),
            },
            seq: Seq(1),
            event: EventKind::AgentOutput {
                run: RunId::new("r1"),
                bytes: TerminalBytes::new("\u{1b}[31mhi\u{1b}[0m"),
            },
            caused_by: None,
        }),
        ServerMessage::Delta(Delta {
            project: ProjectId::new("p1"),
            topic: Topic::Fleet,
            seq: Seq(2),
            event: EventKind::AgentRunStateChanged {
                run: RunId::new("r1"),
                run_state: RunState::Working,
            },
            caused_by: None,
        }),
        ServerMessage::Delta(Delta {
            project: ProjectId::new("p1"),
            topic: Topic::Fleet,
            seq: Seq(3),
            event: EventKind::AgentAwaitingInput {
                run: RunId::new("r1"),
                detail: AwaitingDetail::Menu {
                    options: vec![
                        MenuOption {
                            index: 0,
                            label: "Yes".into(),
                        },
                        MenuOption {
                            index: 1,
                            label: "No, and tell me why".into(),
                        },
                    ],
                },
            },
            caused_by: None,
        }),
        ServerMessage::Delta(Delta {
            project: ProjectId::new("p1"),
            topic: Topic::Fleet,
            seq: Seq(4),
            event: EventKind::AgentRespawned {
                run: RunId::new("r1"),
            },
            caused_by: Some(orc_protocol::domain::CorrelationId::new("corr-1")),
        }),
        ServerMessage::Delta(Delta {
            project: ProjectId::new("p1"),
            topic: Topic::Fleet,
            seq: Seq(5),
            event: EventKind::AgentReaped {
                run: RunId::new("r1"),
            },
            caused_by: None,
        }),
        ServerMessage::Resync(orc_protocol::wire::Resync {
            project: ProjectId::new("p1"),
            topic: Topic::Fleet,
            from: Seq(3),
        }),
        ServerMessage::QueryResult(CommandResultId::query_inbox()),
        ServerMessage::QueryResult(QueryResult {
            id: "q4".into(),
            kind: QueryResultKind::RecentActivity {
                items: vec![
                    ActivityRow {
                        topic: Topic::Fleet,
                        seq: Seq(1),
                        event: EventKind::AgentRunStateChanged {
                            run: RunId::new("r1"),
                            run_state: RunState::Working,
                        },
                        caused_by: None,
                    },
                    ActivityRow {
                        topic: Topic::Fleet,
                        seq: Seq(2),
                        event: EventKind::AgentAwaitingInput {
                            run: RunId::new("r1"),
                            detail: AwaitingDetail::Question,
                        },
                        caused_by: Some(CorrelationId::new("corr-1")),
                    },
                ],
            },
        }),
        ServerMessage::Error(WireError::Unauthorized),
        ServerMessage::Error(WireError::BadRequest {
            detail: "nope".into(),
        }),
    ]
}

/// A small builder for a representative `Inbox` query result (read ≠ resolved + the rollup).
struct CommandResultId;
impl CommandResultId {
    fn query_inbox() -> orc_protocol::wire::QueryResult {
        use orc_protocol::domain::{Condition, ConditionId, ConditionKind, EntityRef, InboxEntry};
        let on = EntityRef::Bead(orc_protocol::domain::BeadId::new("b1"));
        orc_protocol::wire::QueryResult {
            id: "q2".into(),
            kind: orc_protocol::wire::QueryResultKind::Inbox {
                needs_you: 1,
                items: vec![InboxEntry {
                    condition: Condition {
                        id: ConditionId::new("c1"),
                        kind: ConditionKind::Question,
                        on: on.clone(),
                        detail: Some("which db?".into()),
                        cause: None,
                    },
                    needs_you: true,
                    on,
                }],
            },
        }
    }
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
