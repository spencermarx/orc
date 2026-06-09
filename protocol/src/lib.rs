//! `orc-protocol` — the single source-of-truth domain model **and** the daemon↔UI wire schema.
//!
//! The domain model ([`domain`]) is authored first; the wire envelope ([`wire`]) is derived from
//! it. The committed TypeScript bindings under `protocol/bindings/` are generated from these Rust
//! types via `ts-rs` and guarded by a drift gate, so the wire can never be hand-authored
//! independently of the model.
//!
//! Filled out in Phase 0 §3 (domain model) and §4 (wire protocol).
