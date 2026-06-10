//! Agents — the worker sessions that inhabit entities.
//!
//! An [`Agent`] binds a role, the harness it runs, the entity it inhabits, and its validated
//! [`NodeState`](super::NodeState) (run-state × domain-status). Ephemeral agents (Scout, Board,
//! Reviewer, Conflict-resolver) are modeled by [`AgentRole`].

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::ids::{AgentId, BeadId, GoalId, ProjectId, RunId, WorkspaceId};
use super::state_matrix::NodeState;

/// The role an agent plays. Serializes as a TS string union.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum AgentRole {
    /// The workspace-level orchestrator.
    RootOrc,
    /// The project-level orchestrator.
    ProjectOrc,
    /// A goal orchestrator.
    Captain,
    /// A bead engineer.
    Engineer,
    /// A reviewer (ephemeral).
    Reviewer,
    /// An investigation scout (ephemeral).
    Scout,
    /// An Architecture Board member (ephemeral).
    BoardMember,
    /// A merge conflict resolver (ephemeral).
    ConflictResolver,
}

impl AgentRole {
    pub const ALL: [AgentRole; 8] = [
        AgentRole::RootOrc,
        AgentRole::ProjectOrc,
        AgentRole::Captain,
        AgentRole::Engineer,
        AgentRole::Reviewer,
        AgentRole::Scout,
        AgentRole::BoardMember,
        AgentRole::ConflictResolver,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            AgentRole::RootOrc => "root-orc",
            AgentRole::ProjectOrc => "project-orc",
            AgentRole::Captain => "captain",
            AgentRole::Engineer => "engineer",
            AgentRole::Reviewer => "reviewer",
            AgentRole::Scout => "scout",
            AgentRole::BoardMember => "board-member",
            AgentRole::ConflictResolver => "conflict-resolver",
        }
    }

    /// Parse a role back from its stable label (the inverse of [`AgentRole::label`]) — used to rebuild
    /// an agent's identity from its durable `@orc_role` pane cache on respawn/reconcile.
    pub fn from_label(label: &str) -> Option<AgentRole> {
        AgentRole::ALL.into_iter().find(|r| r.label() == label)
    }

    /// Ephemeral agents are spawned for a single task and reaped after.
    pub const fn is_ephemeral(self) -> bool {
        match self {
            AgentRole::Reviewer
            | AgentRole::Scout
            | AgentRole::BoardMember
            | AgentRole::ConflictResolver => true,
            AgentRole::RootOrc
            | AgentRole::ProjectOrc
            | AgentRole::Captain
            | AgentRole::Engineer => false,
        }
    }
}

/// The agent CLI a run wraps. Serializes as a TS string union.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum Harness {
    Claude,
    OpenCode,
    Codex,
    Gemini,
    /// The deterministic test binary (`fake-agent`).
    Fake,
}

impl Harness {
    pub const ALL: [Harness; 5] = [
        Harness::Claude,
        Harness::OpenCode,
        Harness::Codex,
        Harness::Gemini,
        Harness::Fake,
    ];

    /// Whether this harness emits structured signals (hooks/transcript) — the observation substrate.
    /// Others fall back to normalized screen capture.
    pub const fn emits_structured_signals(self) -> bool {
        match self {
            Harness::Claude | Harness::Fake => true,
            Harness::OpenCode | Harness::Codex | Harness::Gemini => false,
        }
    }
}

/// A reference to a node in the entity hierarchy. Adjacently tagged so newtype variants narrow on
/// `entity` and carry their id under `id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "entity", content = "id")]
pub enum EntityRef {
    Workspace(WorkspaceId),
    Project(ProjectId),
    Goal(GoalId),
    Bead(BeadId),
}

/// A worker session inhabiting an entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Agent {
    pub id: AgentId,
    pub run: RunId,
    pub role: AgentRole,
    pub harness: Harness,
    pub inhabits: EntityRef,
    pub state: NodeState,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{DomainStatus, RunState};

    #[test]
    fn exactly_four_roles_are_ephemeral() {
        let n = AgentRole::ALL.iter().filter(|r| r.is_ephemeral()).count();
        assert_eq!(n, 4);
    }

    #[test]
    fn agent_round_trips_with_a_validated_state() {
        let agent = Agent {
            id: AgentId::new("a1"),
            run: RunId::new("r1"),
            role: AgentRole::Engineer,
            harness: Harness::Fake,
            inhabits: EntityRef::Bead(BeadId::new("b1")),
            state: NodeState::new(RunState::Working, DomainStatus::Building).unwrap(),
        };
        let json = serde_json::to_string(&agent).unwrap();
        let back: Agent = serde_json::from_str(&json).unwrap();
        assert_eq!(agent, back);
    }

    #[test]
    fn entity_ref_is_adjacently_tagged() {
        let r = EntityRef::Goal(GoalId::new("g1"));
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"entity":"Goal","id":"g1"}"#
        );
    }
}
