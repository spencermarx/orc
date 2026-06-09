//! `orc-store` — the persistence layer: a normalized typed **write model**, an append-only
//! **activity/outbox log**, and read **projections** (CQRS-lite, not full event sourcing).
//!
//! Correctness-critical state lives in authoritative columns; any read model affecting a live UI
//! promise is updated synchronously in the same transaction. SQLite runs in WAL mode behind a
//! single-writer actor. `store` depends on `engine` and `protocol` (`api → store → engine`).
//!
//! The Phase 0 walking skeleton (§6) needs only the minimal boot migration + the durable cursor;
//! the full write model lands in Phase 2.
