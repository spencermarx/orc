//! `wire` — the typed daemon↔UI envelope (Command / Query / Subscribe·Event), derived from the
//! [`crate::domain`] model and generated to TypeScript via `ts-rs`.
//!
//! Implemented in Phase 0 §4 (envelope, codegen + drift gate, round-trip + `never`-default tests,
//! resume cursor, idempotency).
