//! The typed daemon↔UI envelope.
//!
//! Two discriminated unions — [`ClientMessage`] and [`ServerMessage`] — adjacently tagged on `type`
//! so both Rust and TypeScript narrow exhaustively (no catch-all arm). They carry the three message
//! kinds the protocol defines: **Command** (correlated request/response with an idempotency key),
//! **Query** (snapshot read), and **Subscribe**/**Event** (snapshot-then-delta on a topic).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::{
    BeadView, CommandKind, ConditionHistoryEntry, CorrelationId, CostRollup, DependencyEdge,
    EntityRef, EventKind, EventTag, GoalHistoryEntry, GoalId, GoalView, IdempotencyKey, InboxEntry,
    Plan, ProjectConfigView, ProjectId, ProjectView, RosterEntry,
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
///
/// Not `Eq`: it transitively carries real-valued cost (`EventKind::CostUpdated`, `QueryResultKind::Cost`)
/// where `f64` is `PartialEq` but not `Eq`. `PartialEq` (round-trip tests) is retained.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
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
    /// A lagged subscriber must resync a `(project, topic)` pair (a broadcast was dropped on a full
    /// per-connection buffer).
    Resync(Resync),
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

    // ── UI read-projection cold queries (add-ui-read-projections) ──────────────────────────────────
    /// A cost rollup for any entity scope (spend + tokens + the applicable cap/threshold).
    Cost { scope: EntityRef },
    /// A goal's current structured plan, or absent (a valid pre-synthesis state).
    Plan { goal: GoalId },
    /// A goal's live runs (run/role/entity/state + harness identity).
    Roster { goal: GoalId },
    /// A goal's bead-dependency DAG edges.
    Dependencies { goal: GoalId },
    /// A project's delivered/abandoned goals + their outcome (the Goal History table).
    GoalHistory { project: ProjectId },
    /// A project's resolved conditions (the Inbox History tab).
    ConditionHistory { project: ProjectId },
    /// A project's resolved UI-relevant settings (budget caps + threshold, health timeouts/max-workers,
    /// posture, gate modes — read-only).
    ProjectConfig { project: ProjectId },
    /// A bounded most-recent tail of the project's War-Log (the last `limit` `Fleet` rows), folded
    /// through the same War-Log reducer as the live `Fleet` stream to hydrate the dock cold.
    RecentActivity { project: ProjectId, limit: u32 },
}

/// The unit discriminant of [`QueryKind`] (its first `*Tag` companion — Phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum QueryTag {
    DaemonStatus,
    Projects,
    Inbox,
    Goals,
    Beads,
    Cost,
    Plan,
    Roster,
    Dependencies,
    GoalHistory,
    ConditionHistory,
    ProjectConfig,
    RecentActivity,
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
            QueryKind::Cost { .. } => QueryTag::Cost,
            QueryKind::Plan { .. } => QueryTag::Plan,
            QueryKind::Roster { .. } => QueryTag::Roster,
            QueryKind::Dependencies { .. } => QueryTag::Dependencies,
            QueryKind::GoalHistory { .. } => QueryTag::GoalHistory,
            QueryKind::ConditionHistory { .. } => QueryTag::ConditionHistory,
            QueryKind::ProjectConfig { .. } => QueryTag::ProjectConfig,
            QueryKind::RecentActivity { .. } => QueryTag::RecentActivity,
        }
    }
}

impl QueryTag {
    pub const ALL: [QueryTag; 13] = [
        QueryTag::DaemonStatus,
        QueryTag::Projects,
        QueryTag::Inbox,
        QueryTag::Goals,
        QueryTag::Beads,
        QueryTag::Cost,
        QueryTag::Plan,
        QueryTag::Roster,
        QueryTag::Dependencies,
        QueryTag::GoalHistory,
        QueryTag::ConditionHistory,
        QueryTag::ProjectConfig,
        QueryTag::RecentActivity,
    ];
}

/// The result of a [`Query`]. Internally tagged → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct QueryResult {
    pub id: String,
    pub kind: QueryResultKind,
}

/// Query result payloads. Internally tagged → a TS discriminated union.
///
/// Not `Eq`: the `Cost`/`GoalHistory`/`ProjectConfig` arms carry real-valued cost/budget (`f64`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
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

    // ── UI read-projection cold-query results (add-ui-read-projections) ────────────────────────────
    Cost {
        rollup: CostRollup,
    },
    /// The goal's structured plan, or absent (a valid pre-synthesis state the UI handles).
    Plan {
        plan: Option<Plan>,
    },
    Roster {
        entries: Vec<RosterEntry>,
    },
    Dependencies {
        edges: Vec<DependencyEdge>,
    },
    GoalHistory {
        goals: Vec<GoalHistoryEntry>,
    },
    ConditionHistory {
        conditions: Vec<ConditionHistoryEntry>,
    },
    ProjectConfig {
        config: ProjectConfigView,
    },
    /// The bounded War-Log cold seed (oldest→newest), folded through the live War-Log reducer.
    RecentActivity {
        items: Vec<ActivityRow>,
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
    Cost,
    Plan,
    Roster,
    Dependencies,
    GoalHistory,
    ConditionHistory,
    ProjectConfig,
    RecentActivity,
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
            QueryResultKind::Cost { .. } => QueryResultTag::Cost,
            QueryResultKind::Plan { .. } => QueryResultTag::Plan,
            QueryResultKind::Roster { .. } => QueryResultTag::Roster,
            QueryResultKind::Dependencies { .. } => QueryResultTag::Dependencies,
            QueryResultKind::GoalHistory { .. } => QueryResultTag::GoalHistory,
            QueryResultKind::ConditionHistory { .. } => QueryResultTag::ConditionHistory,
            QueryResultKind::ProjectConfig { .. } => QueryResultTag::ProjectConfig,
            QueryResultKind::RecentActivity { .. } => QueryResultTag::RecentActivity,
        }
    }
}

impl QueryResultTag {
    pub const ALL: [QueryResultTag; 13] = [
        QueryResultTag::DaemonStatus,
        QueryResultTag::Projects,
        QueryResultTag::Inbox,
        QueryResultTag::Goals,
        QueryResultTag::Beads,
        QueryResultTag::Cost,
        QueryResultTag::Plan,
        QueryResultTag::Roster,
        QueryResultTag::Dependencies,
        QueryResultTag::GoalHistory,
        QueryResultTag::ConditionHistory,
        QueryResultTag::ProjectConfig,
        QueryResultTag::RecentActivity,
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Delta {
    pub project: ProjectId,
    pub topic: Topic,
    pub seq: Seq,
    pub event: EventKind,
    /// **War-Log provenance** — the `CorrelationId` rooting the command whose imperative-shell cascade
    /// appended this event, so the client-folded War Log attributes a fan-out to its action. `None` for
    /// events not rooted in a command (liveness, agent output, autonomous re-evaluation). It is
    /// provenance, **not** a UI reconciliation contract: read-your-writes is the synchronous
    /// `CommandResult{Applied|Rejected|Duplicate}`, never a "wait for the full `caused_by` set".
    pub caused_by: Option<CorrelationId>,
}

/// One row of the bounded **`RecentActivity`** cold seed — the War-Log tail the gateway folds through
/// the **same reducer** as the live `Fleet` stream. Mirrors the live [`Delta`] payload (minus the
/// redundant `project`, which the query already scopes) so the cold seed and the live stream share one
/// projection. Carries the per-`(project, Fleet)` **`seq`** (not the internal `log_seq`) so the gateway
/// dedups the cold/live overlap by `(topic, seq)`.
///
/// Not `Eq`: it transitively carries real-valued cost via [`EventKind`] (`f64` is `PartialEq`, not
/// `Eq`), matching [`Delta`]/[`QueryResultKind`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ActivityRow {
    pub topic: Topic,
    pub seq: Seq,
    pub event: EventKind,
    /// War-Log provenance (the `CorrelationId` rooting the command cascade), preserved from the log.
    pub caused_by: Option<CorrelationId>,
}

/// A lag signal for one **`(project, topic)` pair** — the server dropped a broadcast on a full
/// per-connection buffer (tracked per pair, not as one connection-wide bool). Per-topic semantics:
/// for `Fleet` (durable) the client re-`Subscribe`s from `from` and the daemon replays via the
/// activity log; for `AgentStream` (ephemeral, never persisted) the missed terminal bytes are gone —
/// the client shows an honest "reconnected" seam, never a false-complete scrollback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Resync {
    pub project: ProjectId,
    pub topic: Topic,
    /// The last cursor the server is confident the client received for this pair (resume from here).
    pub from: Seq,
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
