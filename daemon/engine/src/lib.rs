//! `orc-engine` — the **pure fold** `(state, event) → (state', commands)` with **zero I/O**.
//!
//! All domain judgment (lifecycle, gates, conditions, the `HealthPolicy`, the bounded review loop)
//! lives here and is exhaustively testable without tmux, SQLite, or the network. Effects live only
//! in `supervisor/` and `api/`. The engine depends only on `orc-protocol`.
//!
//! Filled out across Phases 2–3; Phase 0 §5 provides the table-driven pure-fold test scaffold.

pub mod fold;

pub use fold::{fold, EngineCommand, EngineEvent, FleetState, HealthPolicy};
