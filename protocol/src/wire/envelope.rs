//! The typed daemon↔UI envelope.
//!
//! Two discriminated unions — [`ClientMessage`] and [`ServerMessage`] — adjacently tagged on `type`
//! so both Rust and TypeScript narrow exhaustively (no catch-all arm). They carry the three message
//! kinds the protocol defines: **Command** (correlated request/response with an idempotency key),
//! **Query** (snapshot read), and **Subscribe**/**Event** (snapshot-then-delta on a topic).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::{CommandKind, EventKind, EventTag, IdempotencyKey};
use crate::wire::topic::{Seq, Topic};

/// A message from a client (browser / native shell / mobile) to the daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data")]
pub enum ClientMessage {
    /// Invoke a command (correlated, idempotent).
    Command(Command),
    /// Read a snapshot.
    Query(Query),
    /// Subscribe to a topic, optionally resuming from a cursor.
    Subscribe(Subscribe),
    /// Stop receiving a topic's deltas.
    Unsubscribe(Unsubscribe),
}

/// A message from the daemon to a client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data")]
pub enum ServerMessage {
    /// The correlated result of a [`Command`].
    CommandResult(CommandResult),
    /// The result of a [`Query`].
    QueryResult(QueryResult),
    /// The initial snapshot for a subscription.
    Snapshot(Snapshot),
    /// A subsequent delta on a topic, carrying the per-topic monotonic sequence.
    Delta(Delta),
    /// A protocol-level error.
    Error(WireError),
}

/// A correlated, idempotent command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Command {
    /// Correlates the [`CommandResult`] back to this request.
    pub id: String,
    /// Re-delivery of the same key applies the command exactly once.
    pub idempotency_key: IdempotencyKey,
    pub kind: CommandKind,
}

/// The result of a [`Command`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommandResult {
    pub id: String,
    pub outcome: CommandOutcome,
}

/// The disposition of a command. Internally tagged → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "outcome")]
pub enum CommandOutcome {
    /// Applied for the first time.
    Applied,
    /// A duplicate of an already-applied idempotency key; the original result is replayed.
    Duplicate,
    /// Rejected before applying.
    Rejected { reason: String },
}

/// A snapshot read request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Query {
    pub id: String,
    pub kind: QueryKind,
}

/// What to read. Internally tagged → a TS discriminated union. Skeleton-level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "query")]
pub enum QueryKind {
    /// The daemon's status (version + live agent count).
    DaemonStatus,
}

/// The result of a [`Query`]. Internally tagged → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QueryResult {
    pub id: String,
    pub kind: QueryResultKind,
}

/// Query result payloads. Skeleton-level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "query")]
pub enum QueryResultKind {
    DaemonStatus { version: String, agents: u32 },
}

/// A subscription request. `from` is the resume cursor; absent means "from the start".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Subscribe {
    pub topic: Topic,
    pub from: Option<Seq>,
}

/// Cancel a subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Unsubscribe {
    pub topic: Topic,
}

/// The initial snapshot for a subscription: the cursor the deltas continue from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Snapshot {
    pub topic: Topic,
    pub seq: Seq,
}

/// A delta on a topic, carrying the per-topic monotonic sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Delta {
    pub topic: Topic,
    pub seq: Seq,
    pub event: EventKind,
}

/// A protocol-level error. Internally tagged → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "error")]
pub enum WireError {
    /// The connection failed the localhost/token handshake.
    Unauthorized,
    /// Subscribed to an unknown topic.
    UnknownTopic,
    /// A malformed request.
    BadRequest { detail: String },
}

impl Delta {
    /// The event tag (for routing/metrics without inspecting the payload).
    pub fn event_tag(&self) -> EventTag {
        self.event.tag()
    }
}
