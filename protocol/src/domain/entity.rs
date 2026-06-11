//! The persistent entity hierarchy: Workspace → Project → Goal → Bead.
//!
//! A discriminated union internally tagged on `entity`, so both sides narrow exhaustively. Agents
//! (Captain, Engineer, Reviewer, …) inhabit these entities — see [`super::Agent`].

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::ids::{BeadId, GoalId, ProjectId, WorkspaceId};
use super::phase::LifecyclePhase;

/// A node in the persistent hierarchy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "entity")]
pub enum Entity {
    /// The Root-orc — the top of the hierarchy.
    Workspace { id: WorkspaceId, name: String },
    /// A Project-orc — a codebase under orchestration, with its own autonomy posture and the
    /// location of the git repository it orchestrates. The reserved seeded **system project**
    /// (never orchestrated, never git-executed) is the one exempt row: its repo location is absent.
    Project {
        id: ProjectId,
        workspace: WorkspaceId,
        name: String,
        autonomy: AutonomyPosture,
        /// The repository root (absent only on the system project).
        repo_path: Option<String>,
        /// Where per-bead worktrees are provisioned (absent only on the system project).
        worktree_root: Option<String>,
        /// The base branch goal branches fork from (default `main`).
        default_branch: String,
    },
    /// A Goal — owned by a Captain, spanning one goal branch, currently in one lifecycle phase,
    /// carrying its optional per-goal involve overrides (absent → the project config default).
    Goal {
        id: GoalId,
        project: ProjectId,
        name: String,
        branch: String,
        phase: LifecyclePhase,
        involve: InvolveOverrides,
    },
    /// A Bead — a work item under a goal, worked by a single Engineer, carrying its work detail
    /// (the dispatch brief composes title + description + acceptance criteria).
    Bead {
        id: BeadId,
        goal: GoalId,
        title: String,
        description: String,
        acceptance_criteria: String,
    },
}

/// A project's autonomy posture (set per-project; planning involvement is set per-goal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum AutonomyPosture {
    /// Auto-proceed where safe (the hard safety net is still non-bypassable).
    Yolo,
    /// Confirm at the configured gates.
    Interactive,
}

/// The typed project-class discriminant (schema-enforced: a `Real` project has a repo location; the
/// reserved seeded `System` project is never orchestrated and never git-executed). Consumers key off
/// this, never off magic-id comparisons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ProjectKind {
    System,
    Real,
}

impl ProjectKind {
    pub const ALL: [ProjectKind; 2] = [ProjectKind::System, ProjectKind::Real];
}

/// A per-goal "involve me" choice — the typed override of the project config default at one
/// lifecycle moment. The string→typed mapping happens at the edge; the fold never parses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "involve")]
pub enum InvolveChoice {
    /// Always pause for the user at this moment.
    Always,
    /// Never pause — proceed autonomously.
    Never,
    /// A natural-language condition (routed to the agent; pause-safe until evaluated).
    Conditional { condition: String },
}

/// The optional per-goal involve overrides (plan / goal-review / delivery involvement) — set at
/// `CreateGoal`, carried on `GoalCreated`; a present field overrides the project config default at
/// that moment, an absent one falls through to it. (The carrier the involve gates and the
/// goal-review gate consume.)
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InvolveOverrides {
    pub plan: Option<InvolveChoice>,
    pub goal_review: Option<InvolveChoice>,
    pub delivery: Option<InvolveChoice>,
}

/// A bead's **recorded** git identity, persisted on the bead row at provision time (the rule
/// generates; the record is authoritative). `None` on the row = not-yet-provisioned — a typed state
/// that makes merge-before-provision unrepresentable; every consumer after provisioning (launch-cwd,
/// ff-merge/rebase, the merge-intent journal, reconcile) reads this record, never recomputes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BeadProvision {
    /// The bead branch (`orc/bead/<bead_id>`, off the goal branch).
    pub branch: String,
    /// The provisioned worktree path (`<worktree_root>/<bead_id>`).
    pub worktree: String,
}

impl Entity {
    /// A human label for the entity. Exhaustive match (no catch-all).
    pub fn name(&self) -> &str {
        match self {
            Entity::Workspace { name, .. } => name,
            Entity::Project { name, .. } => name,
            Entity::Goal { name, .. } => name,
            Entity::Bead { title, .. } => title,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goal_round_trips_with_its_phase_and_overrides() {
        let goal = Entity::Goal {
            id: GoalId::new("g1"),
            project: ProjectId::new("p1"),
            name: "fix-auth".into(),
            branch: "fix/auth".into(),
            phase: LifecyclePhase::Build,
            involve: InvolveOverrides {
                plan: Some(InvolveChoice::Never),
                goal_review: None,
                delivery: Some(InvolveChoice::Conditional {
                    condition: "only for schema changes".into(),
                }),
            },
        };
        let json = serde_json::to_string(&goal).unwrap();
        assert!(json.contains(r#""entity":"Goal""#));
        let back: Entity = serde_json::from_str(&json).unwrap();
        assert_eq!(goal, back);
    }

    #[test]
    fn project_round_trips_with_its_repo_location() {
        let project = Entity::Project {
            id: ProjectId::new("p1"),
            workspace: WorkspaceId::new("w1"),
            name: "orc".into(),
            autonomy: AutonomyPosture::Yolo,
            repo_path: Some("/repos/orc".into()),
            worktree_root: Some("/repos/orc-worktrees".into()),
            default_branch: "main".into(),
        };
        let json = serde_json::to_string(&project).unwrap();
        let back: Entity = serde_json::from_str(&json).unwrap();
        assert_eq!(project, back);
    }

    #[test]
    fn bead_carries_its_work_detail() {
        let bead = Entity::Bead {
            id: BeadId::new("b1"),
            goal: GoalId::new("g1"),
            title: "wire it up".into(),
            description: "wire the seam to the supervisor".into(),
            acceptance_criteria: "a fold-dispatched bead spawns".into(),
        };
        let json = serde_json::to_string(&bead).unwrap();
        let back: Entity = serde_json::from_str(&json).unwrap();
        assert_eq!(bead, back);
    }

    #[test]
    fn involve_choice_and_project_kind_never_default() {
        assert!(serde_json::from_str::<InvolveChoice>(r#"{"involve":"Sometimes"}"#).is_err());
        assert!(serde_json::from_str::<ProjectKind>("\"Imaginary\"").is_err());
        assert_eq!(ProjectKind::ALL.len(), 2);
    }

    #[test]
    fn name_is_exhaustive_over_the_hierarchy() {
        let ws = Entity::Workspace {
            id: WorkspaceId::new("w"),
            name: "root".into(),
        };
        assert_eq!(ws.name(), "root");
    }
}
