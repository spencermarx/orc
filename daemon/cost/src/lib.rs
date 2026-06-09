//! `orc-cost` — cost as its own bounded context: telemetry ingestion (Claude Code first), a
//! `session → bead → goal` FK rollup chain with restart-idempotent ingestion, and availability
//! typed as a `Known | Estimated | Unavailable` union (never a nullable float).
//!
//! Implemented in Phase 3; this crate reserves the boundary in the workspace.
