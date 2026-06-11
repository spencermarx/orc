//! Read-model **views** — flattened snapshots of write-model rows for the `Query` results (§6.3).
//!
//! These mirror the persisted entity rows (which carry status/assignee/merge state the structural
//! [`Entity`](super::Entity) union does not), so a query returns precise typed records rather than a
//! stringly map. Generated to TypeScript via `ts-rs` as part of the query-result vocabulary.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::EntityRef;
use super::entity::{AutonomyPosture, BeadProvision, ProjectKind};
use super::ids::{BeadId, GoalId, ProjectId, RunId, WorkspaceId};
use super::phase::LifecyclePhase;
use super::status::DomainStatusKind;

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
    pub status: DomainStatusKind,
    /// The run working it, if assigned.
    pub assignee: Option<RunId>,
    /// The recorded branch/worktree identity — `None` until provisioned (a typed state: a merge
    /// before provisioning is unrepresentable; consumers read this record, never recompute).
    pub provision: Option<BeadProvision>,
    /// Whether its branch has been ff-merged (the second half of the cross-system "done" definition).
    pub merged: bool,
}

/// A live Inbox item — a `Routing::Inbox` open condition surfaced for triage (read ≠ resolved).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InboxEntry {
    pub condition: super::condition::Condition,
    /// Whether it counts toward "Needs you".
    pub needs_you: bool,
    /// The entity it is on (mirrors `condition.on`, hoisted for convenient routing).
    pub on: EntityRef,
}
