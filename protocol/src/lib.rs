//! `orc-protocol` — the single source-of-truth **domain model** ([`domain`]) **and** the daemon↔UI
//! **wire schema** ([`wire`]).
//!
//! The domain model is authored first; the wire envelope is derived from it. The committed
//! TypeScript bindings under `protocol/bindings/` are generated from these Rust types via `ts-rs`
//! and guarded by a drift gate, so the wire can never be hand-authored independently of the model.
//!
//! Design rules (enforced by `CLAUDE.md` and proven by the tests in each module):
//! - **Discriminated unions with exhaustive matching** — no catch-all `_` arm on a domain union, so
//!   adding a variant fails compilation everywhere it must be handled. No type is `#[non_exhaustive]`.
//! - **Illegal states are unrepresentable or rejected at the boundary** — see [`domain::NodeState`].
//! - **Conditions and lifecycle phases are data-driven descriptors**, not scattered conditionals.
//! - **The supervised-worker protocol is parametric** — one definition, instantiated per tier.

pub mod domain;
pub mod wire;
