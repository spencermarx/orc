//! `orc-engine` — the **pure fold** `(state, event) → (state', commands)` with **zero I/O**.
//!
//! All domain judgment (lifecycle, gates, conditions, the `HealthPolicy`, the bounded review loop)
//! lives here and is exhaustively testable without tmux, SQLite, or the network. Effects live only
//! in `supervisor/` and `api/`. The engine depends only on `orc-protocol`.
//!
//! Filled out across Phases 2–3; Phase 0 §5 provides the table-driven pure-fold test scaffold.

pub mod config;
pub mod fold;
pub mod orchestration;
pub mod personas;
pub mod phase_action;

pub use config::{ApprovalGates, Gate, Hook, InvolveGate, OrchestrationConfig};
pub use fold::{
    fold, EngineCommand, EngineEvent, EngineState, FleetState, GitOp, HealthPolicy, MergeAttempt,
    ReviewVerdict,
};
pub use orchestration::{HydratedBead, HydratedGoal, Hydration, OrchestrationState};
pub use phase_action::{InvolveMoment, PhaseAction};
