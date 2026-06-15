//! Branded primitive identifiers.
//!
//! Each id is a distinct newtype over `String`, so a `GoalId` can never be passed where a `BeadId`
//! is expected. On the wire (`ts-rs`) each becomes a TypeScript alias to `string`; the brand lives
//! on the Rust side. Ids are minted by the store/supervisor (ULID/UUIDv7), never in the engine.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

macro_rules! branded_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        // A newtype tuple struct already serializes transparently (as the inner string).
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
        pub struct $name(pub String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_owned())
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }
    };
}

branded_id!(
    /// A workspace (Root-orc) — the top of the entity hierarchy.
    WorkspaceId
);
branded_id!(
    /// A project (Project-orc) — a codebase under orchestration.
    ProjectId
);
branded_id!(
    /// A goal — a unit of delivery owned by a Captain, spanning one goal branch.
    GoalId
);
branded_id!(
    /// A bead — a work item assigned to a single engineer.
    BeadId
);
branded_id!(
    /// An agent (a logical worker — Captain, Engineer, Reviewer, …).
    AgentId
);
branded_id!(
    /// A single supervised *run* of an agent (identity lives in the event log, per ADR-013).
    RunId
);
branded_id!(
    /// A condition occurrence (binds emit↔resolve).
    ConditionId
);
branded_id!(
    /// A command correlation id (request/response pairing).
    CommandId
);
branded_id!(
    /// An event id (per-topic ordering uses the monotonic sequence, not this id).
    EventId
);
branded_id!(
    /// A command idempotency key — re-delivery of the same key applies the command once.
    IdempotencyKey
);
branded_id!(
    /// A **War-Log provenance correlation** — minted from a `Command.id` at its cascade root and
    /// echoed on every `Delta` the imperative-shell cascade appends, so the War Log attributes a
    /// fan-out (gate-release → status → dispatch) to the action that caused it. Distinct from
    /// [`IdempotencyKey`] (a `Duplicate` redelivery shares that, but not the correlation). It is
    /// provenance only — **not** a UI reconciliation contract (read-your-writes is the synchronous
    /// `CommandResult`), and it never enters an `EventKind` payload (a sibling `activity_log` column,
    /// inert to replay → rebuild-equals-incremental holds).
    CorrelationId
);
