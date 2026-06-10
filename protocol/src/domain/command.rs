//! Command kinds — what the UI (or orchestration) asks the daemon to do.
//!
//! These are the *domain* command payloads; the wire wraps each in a correlated, idempotent envelope
//! (see [`crate::wire`]). Phase 1 added agent-control (`Launch`, `SendPrompt`, `AnswerPrompt`, `Halt`).
//! **Phase 2 adds the entity-lifecycle commands** that populate the write model (their *policy* — when
//! to issue them — is Phase-3 orchestration). Respawn/Reap are **engine effects**, not user commands.
//! Every variant is exhaustively tagged with its companion [`CommandTag`] (`tag()` arm + `ALL`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::{AgentRole, EntityRef, Harness};
use super::condition::{AutoResolveTrigger, ConditionKind};
use super::entity::AutonomyPosture;
use super::ids::{BeadId, GoalId, ProjectId, RunId, WorkspaceId};
use super::phase::LifecyclePhase;
use super::status::DomainStatusKind;

/// A typed answer to an agent's permission/question/menu prompt. Mapped to the harness's recorded
/// keystroke grammar by the write path; an answer outside the recorded grammar fails safe to a human.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "answer")]
pub enum PromptAnswer {
    /// Approve a permission request (the safe-affirmative choice).
    Approve,
    /// Deny a permission request.
    Deny,
    /// Select a numbered choice from a menu (0-based).
    Choice { index: u32 },
    /// Provide free-form text in answer to a question.
    Text { text: String },
}

/// A command payload. Internally tagged on `command` → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "command")]
pub enum CommandKind {
    /// A no-op round-trip used to prove idempotent command delivery.
    Ping { nonce: String },
    /// Launch an agent run in an interactive tmux session on the given harness (never `-p`). The run
    /// **inhabits** an entity (`Agent.inhabits`); that binding is persisted **atomically at spawn**
    /// (decision (c) — no unbound window). The worktree cwd, persona, and session id are resolved
    /// supervisor-side at launch.
    Launch {
        harness: Harness,
        role: AgentRole,
        /// The entity the run inhabits — bound at spawn (a fleet run inhabits the system project).
        inhabits: EntityRef,
        /// A human label for the run.
        label: String,
    },
    /// Deliver a prompt to a running agent (readiness-gated bracketed paste + submit).
    SendPrompt { run: RunId, text: String },
    /// Answer a running agent's permission/question/menu prompt with a typed answer.
    AnswerPrompt { run: RunId, answer: PromptAnswer },
    /// Stop a running agent (the user verb that drives an engine `Reap`).
    Halt { run: RunId },

    // ── Phase 2: entity-lifecycle commands (populate the write model) ──────────────────────────────
    /// Create a project under a workspace.
    CreateProject {
        workspace: WorkspaceId,
        name: String,
        autonomy: AutonomyPosture,
    },
    /// Create a goal in a project, on its own branch, at a starting phase.
    CreateGoal {
        project: ProjectId,
        name: String,
        branch: String,
        phase: LifecyclePhase,
    },
    /// Create a bead (work item) under a goal.
    CreateBead {
        project: ProjectId,
        goal: GoalId,
        title: String,
    },
    /// Advance a goal to a lifecycle phase.
    SetGoalPhase {
        project: ProjectId,
        goal: GoalId,
        phase: LifecyclePhase,
    },
    /// Add a dependency edge `bead → depends_on` (rejected at write time if it would form a cycle).
    AddBeadDependency {
        project: ProjectId,
        bead: BeadId,
        depends_on: BeadId,
    },
    /// Set (or clear) a bead's assignee — the run working it.
    AssignBead {
        project: ProjectId,
        bead: BeadId,
        run: Option<RunId>,
    },
    /// Set a bead's domain status.
    SetBeadStatus {
        project: ProjectId,
        bead: BeadId,
        status: DomainStatusKind,
    },
    /// Emit a condition onto an entity (persisted open with its resolution key).
    EmitCondition {
        project: ProjectId,
        kind: ConditionKind,
        on: EntityRef,
        detail: Option<String>,
    },
    /// Resolve the open condition(s) matching a resolution key `(trigger, on)`.
    ResolveCondition {
        project: ProjectId,
        trigger: AutoResolveTrigger,
        on: EntityRef,
    },
}

/// The unit discriminant of [`CommandKind`], for exhaustiveness checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum CommandTag {
    Ping,
    Launch,
    SendPrompt,
    AnswerPrompt,
    Halt,
    CreateProject,
    CreateGoal,
    CreateBead,
    SetGoalPhase,
    AddBeadDependency,
    AssignBead,
    SetBeadStatus,
    EmitCondition,
    ResolveCondition,
}

impl CommandKind {
    /// Exhaustive match (no catch-all) — adding a command fails to compile until it is tagged.
    pub const fn tag(&self) -> CommandTag {
        match self {
            CommandKind::Ping { .. } => CommandTag::Ping,
            CommandKind::Launch { .. } => CommandTag::Launch,
            CommandKind::SendPrompt { .. } => CommandTag::SendPrompt,
            CommandKind::AnswerPrompt { .. } => CommandTag::AnswerPrompt,
            CommandKind::Halt { .. } => CommandTag::Halt,
            CommandKind::CreateProject { .. } => CommandTag::CreateProject,
            CommandKind::CreateGoal { .. } => CommandTag::CreateGoal,
            CommandKind::CreateBead { .. } => CommandTag::CreateBead,
            CommandKind::SetGoalPhase { .. } => CommandTag::SetGoalPhase,
            CommandKind::AddBeadDependency { .. } => CommandTag::AddBeadDependency,
            CommandKind::AssignBead { .. } => CommandTag::AssignBead,
            CommandKind::SetBeadStatus { .. } => CommandTag::SetBeadStatus,
            CommandKind::EmitCondition { .. } => CommandTag::EmitCondition,
            CommandKind::ResolveCondition { .. } => CommandTag::ResolveCondition,
        }
    }
}

impl CommandTag {
    pub const ALL: [CommandTag; 14] = [
        CommandTag::Ping,
        CommandTag::Launch,
        CommandTag::SendPrompt,
        CommandTag::AnswerPrompt,
        CommandTag::Halt,
        CommandTag::CreateProject,
        CommandTag::CreateGoal,
        CommandTag::CreateBead,
        CommandTag::SetGoalPhase,
        CommandTag::AddBeadDependency,
        CommandTag::AssignBead,
        CommandTag::SetBeadStatus,
        CommandTag::EmitCondition,
        CommandTag::ResolveCondition,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ids::ConditionId;

    fn samples() -> Vec<CommandKind> {
        let _ = ConditionId::new("c"); // condition ids are minted store-side, not on commands
        vec![
            CommandKind::Ping {
                nonce: "abc".into(),
            },
            CommandKind::Launch {
                harness: Harness::Claude,
                role: AgentRole::Engineer,
                inhabits: EntityRef::Bead(BeadId::new("b1")),
                label: "build §3".into(),
            },
            CommandKind::SendPrompt {
                run: RunId::new("r1"),
                text: "do the thing".into(),
            },
            CommandKind::AnswerPrompt {
                run: RunId::new("r1"),
                answer: PromptAnswer::Approve,
            },
            CommandKind::Halt {
                run: RunId::new("r1"),
            },
            CommandKind::CreateProject {
                workspace: WorkspaceId::new("w1"),
                name: "orc".into(),
                autonomy: AutonomyPosture::Interactive,
            },
            CommandKind::CreateGoal {
                project: ProjectId::new("p1"),
                name: "fix-auth".into(),
                branch: "goal/fix-auth".into(),
                phase: LifecyclePhase::Build,
            },
            CommandKind::CreateBead {
                project: ProjectId::new("p1"),
                goal: GoalId::new("g1"),
                title: "wire it up".into(),
            },
            CommandKind::SetGoalPhase {
                project: ProjectId::new("p1"),
                goal: GoalId::new("g1"),
                phase: LifecyclePhase::Review,
            },
            CommandKind::AddBeadDependency {
                project: ProjectId::new("p1"),
                bead: BeadId::new("b2"),
                depends_on: BeadId::new("b1"),
            },
            CommandKind::AssignBead {
                project: ProjectId::new("p1"),
                bead: BeadId::new("b1"),
                run: Some(RunId::new("r1")),
            },
            CommandKind::SetBeadStatus {
                project: ProjectId::new("p1"),
                bead: BeadId::new("b1"),
                status: DomainStatusKind::Done,
            },
            CommandKind::EmitCondition {
                project: ProjectId::new("p1"),
                kind: ConditionKind::Question,
                on: EntityRef::Bead(BeadId::new("b1")),
                detail: Some("which db?".into()),
            },
            CommandKind::ResolveCondition {
                project: ProjectId::new("p1"),
                trigger: AutoResolveTrigger::AnswerProvided,
                on: EntityRef::Bead(BeadId::new("b1")),
            },
        ]
    }

    #[test]
    fn every_command_round_trips_and_tags() {
        let kinds = samples();
        // One sample per discriminant; each tags back distinctly.
        assert_eq!(kinds.len(), CommandTag::ALL.len());
        for c in kinds {
            let json = serde_json::to_string(&c).unwrap();
            assert!(json.contains(r#""command":"#), "tagged: {json}");
            assert_eq!(serde_json::from_str::<CommandKind>(&json).unwrap(), c);
            assert!(CommandTag::ALL.contains(&c.tag()));
        }
    }

    #[test]
    fn prompt_answer_round_trips_and_never_defaults() {
        for a in [
            PromptAnswer::Approve,
            PromptAnswer::Deny,
            PromptAnswer::Choice { index: 2 },
            PromptAnswer::Text {
                text: "blue".into(),
            },
        ] {
            let json = serde_json::to_string(&a).unwrap();
            assert_eq!(serde_json::from_str::<PromptAnswer>(&json).unwrap(), a);
        }
        assert!(serde_json::from_str::<CommandKind>(r#"{"command":"Teleport"}"#).is_err());
        assert!(serde_json::from_str::<PromptAnswer>(r#"{"answer":"Maybe"}"#).is_err());
    }
}
