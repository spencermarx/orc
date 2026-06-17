//! `wire` — the typed daemon↔UI envelope (Command / Query / Subscribe·Event), derived from the
//! [`crate::domain`] model and generated to TypeScript via `ts-rs` (drift-gated).
//!
//! See [`envelope`] for the [`ClientMessage`]/[`ServerMessage`] discriminated unions and [`topic`]
//! for the [`Topic`]/[`Seq`] resume-cursor types. The committed `protocol/bindings/` are generated
//! by the `export_bindings` test (`protocol/tests/export_bindings.rs`); CI's wire-drift gate fails
//! on any divergence.

mod envelope;
mod topic;

pub use envelope::{
    ActivityRow, ClientMessage, Command, CommandOutcome, CommandResult, Delta, Query, QueryKind,
    QueryResult, QueryResultKind, QueryResultTag, QueryTag, Resync, ServerMessage, Snapshot,
    Subscribe, Unsubscribe, WireError,
};
pub use topic::{Seq, Topic};
