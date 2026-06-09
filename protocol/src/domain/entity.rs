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
    /// A Project-orc — a codebase under orchestration, with its own autonomy posture.
    Project {
        id: ProjectId,
        workspace: WorkspaceId,
        name: String,
        autonomy: AutonomyPosture,
    },
    /// A Goal — owned by a Captain, spanning one goal branch, currently in one lifecycle phase.
    Goal {
        id: GoalId,
        project: ProjectId,
        name: String,
        branch: String,
        phase: LifecyclePhase,
    },
    /// A Bead — a work item under a goal, worked by a single Engineer.
    Bead {
        id: BeadId,
        goal: GoalId,
        title: String,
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
    fn goal_round_trips_with_its_phase() {
        let goal = Entity::Goal {
            id: GoalId::new("g1"),
            project: ProjectId::new("p1"),
            name: "fix-auth".into(),
            branch: "fix/auth".into(),
            phase: LifecyclePhase::Build,
        };
        let json = serde_json::to_string(&goal).unwrap();
        assert!(json.contains(r#""entity":"Goal""#));
        let back: Entity = serde_json::from_str(&json).unwrap();
        assert_eq!(goal, back);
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
