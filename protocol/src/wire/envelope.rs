//! The typed daemon↔UI envelope.
//!
//! Two discriminated unions — [`ClientMessage`] and [`ServerMessage`] — adjacently tagged on `type`
//! so both Rust and TypeScript narrow exhaustively (no catch-all arm). They carry the three message
//! kinds the protocol defines: **Command** (correlated request/response with an idempotency key),
//! **Query** (snapshot read), and **Subscribe**/**Event** (snapshot-then-delta on a topic).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::{
    BeadView, CommandKind, EventKind, EventTag, GoalId, GoalView, IdempotencyKey, InboxEntry,
    ProjectId, ProjectView,
};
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

/// What to read. Internally tagged → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "query")]
pub enum QueryKind {
    /// The daemon's status (version + live agent count).
    DaemonStatus,
    /// Every project (read-model snapshot).
    Projects,
    /// A project's live Inbox queue + "Needs you" rollup.
    Inbox { project: ProjectId },
    /// A project's goals (read-model snapshot).
    Goals { project: ProjectId },
    /// A goal's beads (read-model snapshot).
    Beads { goal: GoalId },
}

/// The unit discriminant of [`QueryKind`] (its first `*Tag` companion — Phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum QueryTag {
    DaemonStatus,
    Projects,
    Inbox,
    Goals,
    Beads,
}

impl QueryKind {
    /// Exhaustive match (no catch-all).
    pub const fn tag(&self) -> QueryTag {
        match self {
            QueryKind::DaemonStatus => QueryTag::DaemonStatus,
            QueryKind::Projects => QueryTag::Projects,
            QueryKind::Inbox { .. } => QueryTag::Inbox,
            QueryKind::Goals { .. } => QueryTag::Goals,
            QueryKind::Beads { .. } => QueryTag::Beads,
        }
    }
}

impl QueryTag {
    pub const ALL: [QueryTag; 5] = [
        QueryTag::DaemonStatus,
        QueryTag::Projects,
        QueryTag::Inbox,
        QueryTag::Goals,
        QueryTag::Beads,
    ];
}

/// The result of a [`Query`]. Internally tagged → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QueryResult {
    pub id: String,
    pub kind: QueryResultKind,
}

/// Query result payloads. Internally tagged → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "query")]
pub enum QueryResultKind {
    DaemonStatus {
        version: String,
        agents: u32,
    },
    Projects {
        projects: Vec<ProjectView>,
    },
    /// The live Inbox queue (read ≠ resolved) + the "Needs you" rollup.
    Inbox {
        items: Vec<InboxEntry>,
        needs_you: u32,
    },
    Goals {
        goals: Vec<GoalView>,
    },
    Beads {
        beads: Vec<BeadView>,
    },
}

/// The unit discriminant of [`QueryResultKind`] (its first `*Tag` companion — Phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum QueryResultTag {
    DaemonStatus,
    Projects,
    Inbox,
    Goals,
    Beads,
}

impl QueryResultKind {
    /// Exhaustive match (no catch-all).
    pub const fn tag(&self) -> QueryResultTag {
        match self {
            QueryResultKind::DaemonStatus { .. } => QueryResultTag::DaemonStatus,
            QueryResultKind::Projects { .. } => QueryResultTag::Projects,
            QueryResultKind::Inbox { .. } => QueryResultTag::Inbox,
            QueryResultKind::Goals { .. } => QueryResultTag::Goals,
            QueryResultKind::Beads { .. } => QueryResultTag::Beads,
        }
    }
}

impl QueryResultTag {
    pub const ALL: [QueryResultTag; 5] = [
        QueryResultTag::DaemonStatus,
        QueryResultTag::Projects,
        QueryResultTag::Inbox,
        QueryResultTag::Goals,
        QueryResultTag::Beads,
    ];
}

/// A subscription request for one **`(project, topic)` pair**. `from` is the resume cursor for that
/// pair; absent means "from the start". The project scope is mandatory: a client subscribes once per
/// pair (each with its own `from`), so two projects' independent sequence spaces are demuxable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Subscribe {
    pub project: ProjectId,
    pub topic: Topic,
    pub from: Option<Seq>,
}

/// Cancel a subscription for a `(project, topic)` pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Unsubscribe {
    pub project: ProjectId,
    pub topic: Topic,
}

/// The initial snapshot for a `(project, topic)` subscription: the cursor the deltas continue from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Snapshot {
    pub project: ProjectId,
    pub topic: Topic,
    pub seq: Seq,
}

/// A delta on a `(project, topic)` pair, carrying that pair's monotonic sequence. The project scope
/// is what lets a multi-project client demux interleaved deltas (each pair its own sequence space).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Delta {
    pub project: ProjectId,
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
