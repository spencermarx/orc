//! Read-model **views** — flattened snapshots of write-model rows for the `Query` results (§6.3).
//!
//! These mirror the persisted entity rows (which carry status/assignee/merge state the structural
//! [`Entity`](super::Entity) union does not), so a query returns precise typed records rather than a
//! stringly map. Generated to TypeScript via `ts-rs` as part of the query-result vocabulary.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::{AgentRole, EntityRef, Harness};
use super::condition::Condition;
use super::cost::{BudgetConfig, CostFigure};
use super::entity::{AutonomyPosture, BeadProvision, InvolveOverrides, ProjectKind};
use super::gate::GateKind;
use super::ids::{BeadId, GoalId, ProjectId, RunId, WorkspaceId};
use super::phase::LifecyclePhase;
use super::run_state::RunState;
use super::status::DomainStatus;

/// A project row snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProjectView {
    pub id: ProjectId,
    pub workspace: WorkspaceId,
    pub name: String,
    pub autonomy: AutonomyPosture,
    /// The typed project-class discriminant — the system project is typed, never magic-id'd.
    pub kind: ProjectKind,
    /// The repository root (absent only on the system project — schema-enforced).
    pub repo_path: Option<String>,
    /// Where per-bead worktrees are provisioned (absent only on the system project).
    pub worktree_root: Option<String>,
    /// The base branch goal branches fork from.
    pub default_branch: String,
}

/// A goal row snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GoalView {
    pub id: GoalId,
    pub project: ProjectId,
    pub name: String,
    pub branch: String,
    pub phase: LifecyclePhase,
    /// Creation time (store Clock ms) — the source for "age".
    pub created_at: i64,
    /// The authoritative goal-review round (so "REVIEWING · R2" is representable at the goal tier).
    pub review_round: u32,
    /// The goal's per-goal involve-overrides (absent fields fall through to the project config default).
    pub involve: InvolveOverrides,
    /// The gate currently withheld on this goal (Plan / Merge / GoalReview / Delivery), if any — the
    /// §25 gate state the UI renders. `None` = no gate withheld.
    pub withheld_gate: Option<GateKind>,
}

/// A bead row snapshot (carries the status/assignee/merge state the entity union does not).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BeadView {
    pub id: BeadId,
    pub goal: GoalId,
    pub project: ProjectId,
    pub title: String,
    pub description: String,
    pub acceptance_criteria: String,
    /// The **round-bearing** domain status — `Reviewing{round}` ("REVIEWING · R2") survives to the
    /// wire (the round is the authoritative engine-owned counter, never erased to a bare discriminant).
    pub status: DomainStatus,
    /// The run working it, if assigned.
    pub assignee: Option<RunId>,
    /// The recorded branch/worktree identity — `None` until provisioned (a typed state: a merge
    /// before provisioning is unrepresentable; consumers read this record, never recompute). The
    /// authoritative **worktree path** the card footer renders is `provision.worktree`.
    pub provision: Option<BeadProvision>,
    /// Whether its branch has been ff-merged (the second half of the cross-system "done" definition).
    pub merged: bool,
    /// Creation time (store Clock ms) — the source for "age".
    pub created_at: i64,
    /// The in-flight merge state (from the deployed `merge_intent`) for the conflict-resolver surface —
    /// `None` when no merge is in flight. The client composes this with the `Roster` (a live
    /// `ConflictResolver` run) to render conflicting / resolving / settled.
    pub merge: Option<MergeState>,
}

/// The in-flight cross-system merge state for a bead (projected from the deployed `merge_intent`
/// journal). The conflict-resolver card/pane renders this; `Settled` is the recorded ff-merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum MergeState {
    /// A merge intent is recorded and in flight (the journal's `merging` state).
    Merging,
    /// The merge completed (the journal's `merged` state — the ff-merge settled).
    Settled,
}

impl MergeState {
    pub const ALL: [MergeState; 2] = [MergeState::Merging, MergeState::Settled];
}

/// A live Inbox item — a `routing ∈ {Inbox, InboxNotice}` open condition surfaced for triage
/// (read ≠ resolved). An `InboxNotice` (e.g. the soft `BudgetAlert`) carries `needs_you = false`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InboxEntry {
    pub condition: Condition,
    /// Whether it counts toward "Needs you" (an `InboxNotice` never does).
    pub needs_you: bool,
    /// The entity it is on (mirrors `condition.on`, hoisted for convenient routing).
    pub on: EntityRef,
}

/// One member of a goal's live board/roster (`Roster{goal}`) — the run, its role, the entity it
/// inhabits, its liveness state, and **its harness identity** (which CLI is driving it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RosterEntry {
    pub run: RunId,
    pub role: AgentRole,
    pub inhabits: EntityRef,
    pub run_state: RunState,
    /// The run's harness identity (`Claude | Codex | Gemini | OpenCode | Fake`).
    pub harness: Harness,
}

/// One edge of a goal's bead-dependency DAG (`Dependencies{goal}`): `bead` depends on `depends_on`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DependencyEdge {
    pub bead: BeadId,
    pub depends_on: BeadId,
}

/// How a goal completed — the `goal_outcome` result discriminant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum GoalResult {
    /// The goal was delivered (its branch merged / a PR opened).
    Delivered,
    /// The goal was abandoned.
    Abandoned,
}

impl GoalResult {
    pub const ALL: [GoalResult; 2] = [GoalResult::Delivered, GoalResult::Abandoned];

    /// A stable lower-case label (the store column value).
    pub const fn label(self) -> &'static str {
        match self {
            GoalResult::Delivered => "Delivered",
            GoalResult::Abandoned => "Abandoned",
        }
    }
}

/// One completed goal in a project's Goal History (`GoalHistory{project}`) — the §13 history row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct GoalHistoryEntry {
    pub goal: GoalId,
    pub name: String,
    pub result: GoalResult,
    /// Whether the goal branch ff-merged.
    pub merged: bool,
    /// The PR / merge identifier (e.g. "PR#412"), if recorded.
    pub pr_id: Option<String>,
    /// The **point-in-time** spend snapshot at completion (the goal's runs may later be reaped, so a
    /// live `Cost{Goal}` MAY diverge — History reports the snapshot). The honest availability union.
    pub final_cost: CostFigure,
    /// Completion time (store Clock ms).
    pub at_ms: i64,
}

/// One resolved condition in a project's Inbox History (`ConditionHistory{project}`) — the audit of
/// what was raised and cleared (with its typed `cause` and the trigger that resolved it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConditionHistoryEntry {
    pub condition: Condition,
    /// Whether it counted toward "Needs you" while open.
    pub needs_you: bool,
    /// The entity it was on (mirrors `condition.on`).
    pub on: EntityRef,
}

/// A binary approval-gate mode (the wire mirror of the engine's `Gate`) — read-only here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum GateMode {
    /// Confirm with a human (under an Interactive posture).
    Ask,
    /// Proceed without a human gate.
    Auto,
}

impl GateMode {
    pub const ALL: [GateMode; 2] = [GateMode::Ask, GateMode::Auto];
}

/// The resolved, UI-relevant per-project settings (`ProjectConfig{project}`) — projected from the
/// resolved config, **read-only** (editing is a Phase-5 Settings + config-write concern; config files
/// stay the source of truth). Budget caps + threshold ride the [`BudgetConfig`]; the lifecycle health
/// settings (stall/restart timeouts, max-workers) and gate modes round out what the §28 settings
/// surfaces render.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ProjectConfigView {
    pub project: ProjectId,
    pub posture: AutonomyPosture,
    /// Budget caps + alert threshold (read-only; from the resolved `BudgetConfig`).
    pub budget: BudgetConfig,
    /// The dispatch gate mode.
    pub dispatch_gate: GateMode,
    /// The merge gate mode.
    pub merge_gate: GateMode,
    /// The per-project concurrent-engineer cap.
    pub max_workers: u32,
    /// Max dev-review rounds before escalation.
    pub max_review_rounds: u32,
    /// Max goal-review rounds before escalation.
    pub max_goal_rounds: u32,
    /// The stall timeout (ms) — a Working/Idle run idle past this is Stalled.
    pub stall_ms: u32,
    /// The restart timeout (ms) — a Stalled run past this is auto-respawned.
    pub restart_ms: u32,
}
