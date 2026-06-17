//! The domain model — the single source of truth for the system's core types.
//!
//! Authored before the wire ([`crate::wire`]) so the contract is *derived* from a modeled domain
//! rather than frozen over an unmodeled one. Every union here narrows exhaustively; the
//! `RunState × DomainStatus` legal matrix makes the v1 stale/blocked/unanswered leaks
//! unrepresentable or rejected at the boundary.

mod agent;
mod command;
mod condition;
mod cost;
mod entity;
mod event;
mod gate;
mod ids;
mod liveness;
mod observation;
mod phase;
mod plan;
mod run_state;
mod state_matrix;
mod status;
mod supervised_worker;
mod terminal;
mod view;

pub use agent::{Agent, AgentRole, EntityRef, Harness};
pub use command::{
    AgentCommand, AgentCommandTag, CommandFamily, CommandKind, EntityCommand, EntityCommandTag,
    PersonaRef, PromptAnswer,
};
pub use condition::{
    AutoResolveTrigger, Condition, ConditionCause, ConditionDescriptor, ConditionKind, NeedsYou,
    Routing, CONDITION_CAUSES, CONDITION_KINDS,
};
pub use cost::{BudgetConfig, CostFigure, CostFigureTag, CostObserved, CostRollup};
pub use entity::{
    AutonomyPosture, BeadProvision, Entity, InvolveChoice, InvolveOverrides, ProjectKind,
};
pub use event::{EventKind, EventTag};
pub use gate::{GateKind, GATE_KINDS};
pub use ids::{
    AgentId, BeadId, CommandId, ConditionId, CorrelationId, EventId, GoalId, IdempotencyKey,
    ProjectId, RunId, WorkspaceId,
};
pub use liveness::{AwaitingDetail, AwaitingKind, LivenessFact, MenuOption};
pub use observation::{
    arbitrate, AgentObservation, FidelityEntry, FidelityMatrix, ObservationSource,
};
pub use phase::{LifecyclePhase, LifecycleRail, PhaseDescriptor, LIFECYCLE_PHASES};
pub use plan::{DecisionPoint, Plan, PlanMode, PlannedBead, PLAN_MODES};
pub use run_state::RunState;
pub use state_matrix::{
    allowed_run_states, is_legal, legal_combinations, IllegalStateError, NodeState,
};
pub use status::{DomainStatus, DomainStatusKind};
pub use supervised_worker::{
    supervised_worker_for, DomainSignal, DomainSignalTag, FoundKind, ReviewVerdict,
    ReviewVerdictTag, SupervisedWorker, SupervisionTier, SupervisorDirective, WorkerSignal,
    WorkerSignalTag,
};
pub use terminal::TerminalBytes;
pub use view::{
    BeadView, ConditionHistoryEntry, DependencyEdge, GateMode, GoalHistoryEntry, GoalResult,
    GoalView, InboxEntry, MergeState, ProjectConfigView, ProjectView, RosterEntry,
};
