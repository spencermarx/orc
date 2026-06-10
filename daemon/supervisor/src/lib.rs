//! `orc-supervisor` — **effects at the edge**: the daemon's private tmux server, pane lifecycle,
//! harness adapters, the readiness-gated write path, and the emission of raw typed `LivenessFact`s.
//!
//! Identity lives in the event log; `@orc_*` pane options are an opaque, reconcilable cache. The
//! supervisor **never** decides domain health — it only reports facts; the engine's `HealthPolicy`
//! folds them. `supervisor` depends on `engine` and `protocol` (`supervisor → engine`).
//!
//! The full supervision contract is Phase 1; Phase 0 §6 provides the minimal
//! launch → stream → reconcile needed to prove the walking skeleton.

pub mod adapter;
pub mod launch;
pub mod tmux;

pub use adapter::{
    adapters, fidelity_matrix, Adapter, AdapterLaunch, CostSource, HarnessAdapter, SpawnCommand,
};
pub use launch::{harness_token, launch, AgentLaunch};
pub use tmux::{PaneInfo, TmuxServer};
