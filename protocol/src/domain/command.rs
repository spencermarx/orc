//! Command kinds — what the UI (or orchestration) asks the daemon to do, **split by family**.
//!
//! These are the *domain* command payloads; the wire wraps each in a correlated, idempotent envelope
//! (see [`crate::wire`]). The union is split by **family** so routing a command to the wrong seam is
//! unrepresentable, not prose-forbidden (the deployed single-enum shape is what allowed the silent
//! drop of fold-emitted agent-control commands):
//!
//! - [`EntityCommand`] — the entity-lifecycle family, applied through the **transactional store
//!   seam** (one SQLite transaction: idempotency → write model → activity append → projection).
//! - [`AgentCommand`] — the agent-control family, executed via the **supervisor/engine** (tmux
//!   spawn/write effects + the fold's `Approve`/`Resume` inputs). The store seam can never see one.
//!
//! Respawn/Reap are **engine effects**, not user commands. Every variant is exhaustively tagged with
//! its family's companion `*Tag` (`tag()` arm + `ALL`); the wrapper itself tags with
//! [`CommandFamily`].

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::{AgentRole, EntityRef, Harness};
use super::condition::{AutoResolveTrigger, ConditionCause, ConditionKind};
use super::entity::InvolveOverrides;
use super::gate::GateKind;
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

/// A command payload — **one wire wrapper**, internally tagged on `family`, each family internally
/// tagged on `command` → a doubly-discriminated TS union. `apply_domain`/`handle_command` match the
/// family exhaustively (entity-lifecycle → the store seam; agent-control → the supervisor/engine), so
/// misrouting is a **compile error**, never a swallowed runtime rejection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "family")]
pub enum CommandKind {
    /// The entity-lifecycle family (the transactional store seam).
    Entity(EntityCommand),
    /// The agent-control family (the supervisor/engine — never the store seam).
    AgentControl(AgentCommand),
}

/// The unit discriminant of [`CommandKind`]'s family split.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum CommandFamily {
    Entity,
    AgentControl,
}

impl CommandKind {
    /// Exhaustive match (no catch-all).
    pub const fn family(&self) -> CommandFamily {
        match self {
            CommandKind::Entity(_) => CommandFamily::Entity,
            CommandKind::AgentControl(_) => CommandFamily::AgentControl,
        }
    }
}

impl CommandFamily {
    pub const ALL: [CommandFamily; 2] = [CommandFamily::Entity, CommandFamily::AgentControl];
}

impl From<EntityCommand> for CommandKind {
    fn from(cmd: EntityCommand) -> Self {
        CommandKind::Entity(cmd)
    }
}

impl From<AgentCommand> for CommandKind {
    fn from(cmd: AgentCommand) -> Self {
        CommandKind::AgentControl(cmd)
    }
}

/// The typed **persona selector** on the launch carrier. `Role` resolves by the run's role —
/// `{project}/.orc/{role}.md` > `{personas}/{role}.md`, layered **additively** onto the harness's
/// own config (the deployed control-plane requirement). `Named` selects a specific persona file by
/// stem through the same resolution order — the stable seam 3b's per-member board disciplines ride.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "persona", content = "value")]
pub enum PersonaRef {
    /// Resolve the persona from the agent's role (the default selector).
    Role(AgentRole),
    /// Select a specific named persona (e.g. a board member's discipline).
    Named(String),
}

// ── The agent-control family ────────────────────────────────────────────────────────────────────────

/// An agent-control command — executed via the supervisor (tmux effects) or routed into the engine
/// fold (`Approve`/`ProvideAnswer`), **never** the store's lifecycle seam (the type makes that
/// unrepresentable). The fold emits `Launch`/`SendPrompt` on the live path; `Ping`/`AnswerPrompt`/
/// `Halt`/`Approve`/`ProvideAnswer` are client verbs today.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "command")]
pub enum AgentCommand {
    /// A no-op round-trip used to prove idempotent command delivery.
    Ping { nonce: String },
    /// Launch an agent run in an interactive tmux session on the given harness (never `-p`). The run
    /// **inhabits** an entity (`Agent.inhabits`); that binding is persisted **atomically at spawn**
    /// (decision (c) — no unbound window). The worktree cwd and session id are resolved at launch;
    /// the persona is selected by the typed [`PersonaRef`] (role-resolved by default, additive).
    Launch {
        harness: Harness,
        role: AgentRole,
        /// The entity the run inhabits — bound at spawn (a fleet run inhabits the system project).
        inhabits: EntityRef,
        /// A human label for the run.
        label: String,
        /// The typed persona selector (resolved + injected additively at launch).
        persona: PersonaRef,
        /// An optional kickoff brief delivered to the run right after spawn (readiness-gated) —
        /// how a fold-launched ephemeral agent (a reviewer) receives *what* to do, since the fold
        /// cannot know the run id before the spawn. `None` for runs briefed by another channel
        /// (a dispatched engineer's brief rides its `BeadAssigned`).
        kickoff: Option<String>,
    },
    /// Deliver a prompt to a running agent (readiness-gated bracketed paste + submit).
    SendPrompt { run: RunId, text: String },
    /// Answer a running agent's permission/question/menu prompt with a typed answer.
    AnswerPrompt { run: RunId, answer: PromptAnswer },
    /// Stop a running agent (the user verb that drives an engine `Reap`).
    Halt { run: RunId },
    /// Release the one withheld gate on an entity (dispatch / merge / goal-review / delivery / plan —
    /// at most one per entity) — the wire producer of `EngineEvent::Approve`. The generic release
    /// resolves the gate's paired condition and performs its gated effect. Without it the default
    /// posture parks forever. For a `GateKind::Plan` withhold (3b) the approval carries the
    /// `plan_version` it approves — a stale-version approval is rejected by the fold; the four
    /// non-plan gates carry `None`.
    Approve {
        on: EntityRef,
        plan_version: Option<u32>,
    },
    /// Answer an open QUESTION / clear a BLOCKED on an entity — the wire producer of
    /// `EngineEvent::Resume` (the answer is delivered down-channel, the condition resolved, and the
    /// worker resumed, so the loop **closes**).
    ProvideAnswer { on: EntityRef, text: String },
}

/// The unit discriminant of [`AgentCommand`], for exhaustiveness checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum AgentCommandTag {
    Ping,
    Launch,
    SendPrompt,
    AnswerPrompt,
    Halt,
    Approve,
    ProvideAnswer,
}

impl AgentCommand {
    /// Exhaustive match (no catch-all) — adding a command fails to compile until it is tagged.
    pub const fn tag(&self) -> AgentCommandTag {
        match self {
            AgentCommand::Ping { .. } => AgentCommandTag::Ping,
            AgentCommand::Launch { .. } => AgentCommandTag::Launch,
            AgentCommand::SendPrompt { .. } => AgentCommandTag::SendPrompt,
            AgentCommand::AnswerPrompt { .. } => AgentCommandTag::AnswerPrompt,
            AgentCommand::Halt { .. } => AgentCommandTag::Halt,
            AgentCommand::Approve { .. } => AgentCommandTag::Approve,
            AgentCommand::ProvideAnswer { .. } => AgentCommandTag::ProvideAnswer,
        }
    }
}

impl AgentCommandTag {
    pub const ALL: [AgentCommandTag; 7] = [
        AgentCommandTag::Ping,
        AgentCommandTag::Launch,
        AgentCommandTag::SendPrompt,
        AgentCommandTag::AnswerPrompt,
        AgentCommandTag::Halt,
        AgentCommandTag::Approve,
        AgentCommandTag::ProvideAnswer,
    ];
}

// ── The entity-lifecycle family ─────────────────────────────────────────────────────────────────────

/// An entity-lifecycle command — applied through the transactional store seam (their *policy* — when
/// to issue them — is the orchestration fold's).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "command")]
pub enum EntityCommand {
    /// Create a project under a workspace, naming the repository it orchestrates. (A created
    /// project is always `ProjectKind::Real` — the reserved system project is seeded, never
    /// created over the wire.)
    CreateProject {
        workspace: WorkspaceId,
        name: String,
        /// The repository root.
        repo_path: String,
        /// Where per-bead worktrees are provisioned.
        worktree_root: String,
        /// The base branch goal branches fork from; absent → the documented default `main`
        /// (resolved by the seam — the `ProjectCreated` event carries the resolved value).
        default_branch: Option<String>,
    },
    /// Create a goal in a project, on its own branch, at a starting phase, with its optional
    /// per-goal involve overrides (absent fields fall through to the project config default).
    CreateGoal {
        project: ProjectId,
        name: String,
        branch: String,
        phase: LifecyclePhase,
        involve: InvolveOverrides,
        /// The board's **planning seed** — the user's direction or pasted plan, **distinct from
        /// `name`** (a short label). The co-planning board's `detect_plan_mode` keys off this
        /// (`None` ⇒ Draft / a direction ⇒ Extend / a pasted plan ⇒ Critique). Persisted on the
        /// goal row; never derived from or overloaded onto `name`.
        planning_seed: Option<String>,
    },
    /// Create a bead (work item) under a goal, carrying its work detail (3b's decomposition sets
    /// these; the dispatch brief composes them).
    CreateBead {
        project: ProjectId,
        goal: GoalId,
        title: String,
        description: String,
        acceptance_criteria: String,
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
    /// Emit a condition onto an entity (persisted open with its resolution key). `cause` is the typed
    /// reason (3c) — `Some(Budget)` for a budget `Escalation`, `None` where the kind is the reason.
    EmitCondition {
        project: ProjectId,
        kind: ConditionKind,
        on: EntityRef,
        detail: Option<String>,
        cause: Option<ConditionCause>,
    },
    /// Resolve the open condition(s) matching a resolution key `(trigger, on)`.
    ResolveCondition {
        project: ProjectId,
        trigger: AutoResolveTrigger,
        on: EntityRef,
    },
    /// Withhold a gate on an entity (persisted open; at most one per entity). The durable analog of
    /// `EmitCondition` — the record a withheld gate survives a restart through.
    WithholdGate {
        project: ProjectId,
        kind: GateKind,
        on: EntityRef,
    },
    /// Release the withheld gate on an entity (the generic `Approve` release; the durable analog of
    /// `ResolveCondition`). The fold additionally resolves the gate's paired condition.
    ReleaseGate {
        project: ProjectId,
        kind: GateKind,
        on: EntityRef,
    },
}

/// The unit discriminant of [`EntityCommand`], for exhaustiveness checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum EntityCommandTag {
    CreateProject,
    CreateGoal,
    CreateBead,
    SetGoalPhase,
    AddBeadDependency,
    AssignBead,
    SetBeadStatus,
    EmitCondition,
    ResolveCondition,
    WithholdGate,
    ReleaseGate,
}

impl EntityCommand {
    /// Exhaustive match (no catch-all) — adding a command fails to compile until it is tagged.
    pub const fn tag(&self) -> EntityCommandTag {
        match self {
            EntityCommand::CreateProject { .. } => EntityCommandTag::CreateProject,
            EntityCommand::CreateGoal { .. } => EntityCommandTag::CreateGoal,
            EntityCommand::CreateBead { .. } => EntityCommandTag::CreateBead,
            EntityCommand::SetGoalPhase { .. } => EntityCommandTag::SetGoalPhase,
            EntityCommand::AddBeadDependency { .. } => EntityCommandTag::AddBeadDependency,
            EntityCommand::AssignBead { .. } => EntityCommandTag::AssignBead,
            EntityCommand::SetBeadStatus { .. } => EntityCommandTag::SetBeadStatus,
            EntityCommand::EmitCondition { .. } => EntityCommandTag::EmitCondition,
            EntityCommand::ResolveCondition { .. } => EntityCommandTag::ResolveCondition,
            EntityCommand::WithholdGate { .. } => EntityCommandTag::WithholdGate,
            EntityCommand::ReleaseGate { .. } => EntityCommandTag::ReleaseGate,
        }
    }

    /// The project a command targets — `None` only for `CreateProject` (which mints one; its
    /// `ProjectCreated` event carries the minted id). Exhaustive match (no catch-all).
    pub const fn project(&self) -> Option<&ProjectId> {
        match self {
            EntityCommand::CreateProject { .. } => None,
            EntityCommand::CreateGoal { project, .. }
            | EntityCommand::CreateBead { project, .. }
            | EntityCommand::SetGoalPhase { project, .. }
            | EntityCommand::AddBeadDependency { project, .. }
            | EntityCommand::AssignBead { project, .. }
            | EntityCommand::SetBeadStatus { project, .. }
            | EntityCommand::EmitCondition { project, .. }
            | EntityCommand::ResolveCondition { project, .. }
            | EntityCommand::WithholdGate { project, .. }
            | EntityCommand::ReleaseGate { project, .. } => Some(project),
        }
    }
}

impl EntityCommandTag {
    pub const ALL: [EntityCommandTag; 11] = [
        EntityCommandTag::CreateProject,
        EntityCommandTag::CreateGoal,
        EntityCommandTag::CreateBead,
        EntityCommandTag::SetGoalPhase,
        EntityCommandTag::AddBeadDependency,
        EntityCommandTag::AssignBead,
        EntityCommandTag::SetBeadStatus,
        EntityCommandTag::EmitCondition,
        EntityCommandTag::ResolveCondition,
        EntityCommandTag::WithholdGate,
        EntityCommandTag::ReleaseGate,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ids::ConditionId;

    fn agent_samples() -> Vec<AgentCommand> {
        vec![
            AgentCommand::Ping {
                nonce: "abc".into(),
            },
            AgentCommand::Launch {
                harness: Harness::Claude,
                role: AgentRole::Engineer,
                inhabits: EntityRef::Bead(BeadId::new("b1")),
                label: "build §3".into(),
                persona: PersonaRef::Role(AgentRole::Engineer),
                kickoff: None,
            },
            AgentCommand::SendPrompt {
                run: RunId::new("r1"),
                text: "do the thing".into(),
            },
            AgentCommand::AnswerPrompt {
                run: RunId::new("r1"),
                answer: PromptAnswer::Approve,
            },
            AgentCommand::Halt {
                run: RunId::new("r1"),
            },
            AgentCommand::Approve {
                on: EntityRef::Bead(BeadId::new("b1")),
                plan_version: None,
            },
            AgentCommand::ProvideAnswer {
                on: EntityRef::Bead(BeadId::new("b1")),
                text: "use postgres".into(),
            },
        ]
    }

    fn entity_samples() -> Vec<EntityCommand> {
        let _ = ConditionId::new("c"); // condition ids are minted store-side, not on commands
        vec![
            EntityCommand::CreateProject {
                workspace: WorkspaceId::new("w1"),
                name: "orc".into(),
                repo_path: "/repos/orc".into(),
                worktree_root: "/repos/orc-worktrees".into(),
                default_branch: None,
            },
            EntityCommand::CreateGoal {
                project: ProjectId::new("p1"),
                name: "fix-auth".into(),
                branch: "goal/fix-auth".into(),
                phase: LifecyclePhase::Build,
                involve: InvolveOverrides::default(),
                planning_seed: Some("critique this plan: …".into()),
            },
            EntityCommand::CreateBead {
                project: ProjectId::new("p1"),
                goal: GoalId::new("g1"),
                title: "wire it up".into(),
                description: "wire the seam".into(),
                acceptance_criteria: "it spawns".into(),
            },
            EntityCommand::SetGoalPhase {
                project: ProjectId::new("p1"),
                goal: GoalId::new("g1"),
                phase: LifecyclePhase::Review,
            },
            EntityCommand::AddBeadDependency {
                project: ProjectId::new("p1"),
                bead: BeadId::new("b2"),
                depends_on: BeadId::new("b1"),
            },
            EntityCommand::AssignBead {
                project: ProjectId::new("p1"),
                bead: BeadId::new("b1"),
                run: Some(RunId::new("r1")),
            },
            EntityCommand::SetBeadStatus {
                project: ProjectId::new("p1"),
                bead: BeadId::new("b1"),
                status: DomainStatusKind::Done,
            },
            EntityCommand::EmitCondition {
                project: ProjectId::new("p1"),
                kind: ConditionKind::Question,
                on: EntityRef::Bead(BeadId::new("b1")),
                detail: Some("which db?".into()),
                cause: None,
            },
            EntityCommand::ResolveCondition {
                project: ProjectId::new("p1"),
                trigger: AutoResolveTrigger::AnswerProvided,
                on: EntityRef::Bead(BeadId::new("b1")),
            },
            EntityCommand::WithholdGate {
                project: ProjectId::new("p1"),
                kind: GateKind::Merge,
                on: EntityRef::Bead(BeadId::new("b1")),
            },
            EntityCommand::ReleaseGate {
                project: ProjectId::new("p1"),
                kind: GateKind::Delivery,
                on: EntityRef::Goal(GoalId::new("g1")),
            },
        ]
    }

    #[test]
    fn every_agent_command_round_trips_and_tags() {
        let kinds = agent_samples();
        // One sample per discriminant; each tags back distinctly.
        assert_eq!(kinds.len(), AgentCommandTag::ALL.len());
        for c in kinds {
            let wrapped = CommandKind::AgentControl(c.clone());
            let json = serde_json::to_string(&wrapped).unwrap();
            assert!(
                json.contains(r#""family":"AgentControl""#),
                "tagged: {json}"
            );
            assert!(json.contains(r#""command":"#), "tagged: {json}");
            assert_eq!(serde_json::from_str::<CommandKind>(&json).unwrap(), wrapped);
            assert!(AgentCommandTag::ALL.contains(&c.tag()));
            assert_eq!(wrapped.family(), CommandFamily::AgentControl);
        }
    }

    #[test]
    fn every_entity_command_round_trips_and_tags() {
        let kinds = entity_samples();
        assert_eq!(kinds.len(), EntityCommandTag::ALL.len());
        for c in kinds {
            let wrapped = CommandKind::Entity(c.clone());
            let json = serde_json::to_string(&wrapped).unwrap();
            assert!(json.contains(r#""family":"Entity""#), "tagged: {json}");
            assert!(json.contains(r#""command":"#), "tagged: {json}");
            assert_eq!(serde_json::from_str::<CommandKind>(&json).unwrap(), wrapped);
            assert!(EntityCommandTag::ALL.contains(&c.tag()));
            assert_eq!(wrapped.family(), CommandFamily::Entity);
        }
    }

    #[test]
    fn every_entity_command_names_its_project_except_create_project() {
        for c in entity_samples() {
            match c.tag() {
                EntityCommandTag::CreateProject => assert!(c.project().is_none()),
                _ => assert!(c.project().is_some(), "{:?} must name its project", c.tag()),
            }
        }
    }

    #[test]
    fn unknown_families_and_commands_never_default() {
        // An unknown family is rejected, never folded into a default arm.
        assert!(serde_json::from_str::<CommandKind>(r#"{"family":"Telepathy"}"#).is_err());
        // A known family with an unknown command is rejected.
        assert!(
            serde_json::from_str::<CommandKind>(r#"{"family":"Entity","command":"Teleport"}"#)
                .is_err()
        );
        assert!(serde_json::from_str::<CommandKind>(
            r#"{"family":"AgentControl","command":"Teleport"}"#
        )
        .is_err());
        // A command from the WRONG family is rejected — misrouting is unrepresentable on the wire too.
        assert!(
            serde_json::from_str::<CommandKind>(r#"{"family":"Entity","command":"Launch"}"#)
                .is_err()
        );
        assert!(serde_json::from_str::<CommandKind>(
            r#"{"family":"AgentControl","command":"CreateBead"}"#
        )
        .is_err());
    }

    #[test]
    fn persona_ref_round_trips_and_never_defaults() {
        for p in [
            PersonaRef::Role(AgentRole::Engineer),
            PersonaRef::Named("security".into()),
        ] {
            let json = serde_json::to_string(&p).unwrap();
            assert!(json.contains(r#""persona":"#), "tagged: {json}");
            assert_eq!(serde_json::from_str::<PersonaRef>(&json).unwrap(), p);
        }
        assert!(serde_json::from_str::<PersonaRef>(r#"{"persona":"Vibes","value":"x"}"#).is_err());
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
        assert!(serde_json::from_str::<PromptAnswer>(r#"{"answer":"Maybe"}"#).is_err());
    }
}
