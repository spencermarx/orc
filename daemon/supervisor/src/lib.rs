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
pub mod control;
pub mod launch;
pub mod lifecycle;
pub mod observation;
pub mod reaper;
pub mod tmux;
pub mod write;

pub use adapter::{
    adapter_for, adapters, fidelity_matrix, Adapter, AdapterLaunch, CostSource, HarnessAdapter,
    SpawnCommand,
};
pub use control::{ControlClient, ControlEvent};
pub use launch::{harness_from_token, harness_token, launch, AgentLaunch};
pub use lifecycle::{fact_for, PaneLifecycle, Watchdog};
pub use observation::{
    content_hash, normalize, observe_costs, observe_costs_file, observe_domain_signal,
    observe_domain_signal_file, observe_domain_signals, observe_domain_signals_file,
    observe_transcript, observe_transcript_file, Hysteresis,
};
pub use reaper::{orphans, pane_is_gone, reconcile_orphans, teardown, OrphanDisposition};
pub use tmux::{PaneInfo, TmuxServer};
pub use write::{answer_prompt, buffer_name, deliver_prompt, AnswerOutcome, WriteQueue};
