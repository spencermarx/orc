//! Event kinds — what the daemon publishes to subscribers (and appends to the activity log).
//!
//! These are the *domain* event payloads; the wire wraps each in a topic delta carrying the
//! per-topic monotonic sequence (see [`crate::wire`]). Phase 1 added the supervision facts (spawn,
//! awaiting, respawn, reap). **Phase 2 adds the entity-lifecycle activity events** that populate the
//! write model — without them there is nothing to fold and conditions have no trigger. Every variant
//! is exhaustively tagged with its companion [`EventTag`] (`tag()` arm + `ALL`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::{AgentRole, EntityRef, Harness};
use super::condition::{AutoResolveTrigger, ConditionCause, ConditionKind};
use super::cost::CostFigure;
use super::entity::{AutonomyPosture, InvolveOverrides};
use super::gate::GateKind;
use super::ids::{BeadId, ConditionId, GoalId, ProjectId, RunId, WorkspaceId};
use super::liveness::AwaitingDetail;
use super::phase::LifecyclePhase;
use super::plan::Plan;
#[cfg(test)]
use super::plan::PlanMode;
use super::run_state::RunState;
use super::status::DomainStatus;
use super::supervised_worker::ReviewVerdict;
use super::terminal::TerminalBytes;

/// An event payload. Internally tagged on `event` → a TS discriminated union.
///
/// Not `Eq`: the `CostUpdated` arm carries a [`CostFigure`] (real dollars), and `f64` is `PartialEq`
/// but not `Eq` (NaN). Equality is still available via `PartialEq` (round-trip tests, fold assertions).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "event")]
pub enum EventKind {
    /// The daemon finished booting (migrate → reconcile → resume) and is serving.
    DaemonReady { version: String },
    /// An agent run was launched in a tmux pane.
    AgentSpawned {
        run: RunId,
        role: AgentRole,
        harness: Harness,
    },
    /// A chunk of an agent's streamed pane output — raw terminal bytes (incl. SGR/CSI), tailed from
    /// the durable `pipe-pane` log and rendered through a VT parser (see [`TerminalBytes`]).
    AgentOutput { run: RunId, bytes: TerminalBytes },
    /// An agent's liveness state changed (the engine's `HealthPolicy` output).
    AgentRunStateChanged { run: RunId, run_state: RunState },
    /// An agent is blocked awaiting human input — carrying the option-bearing [`AwaitingDetail`] so a
    /// `Menu` await reaches the UI with its renderable options.
    AgentAwaitingInput { run: RunId, detail: AwaitingDetail },
    /// A stalled agent was auto-respawned in its existing worktree (an engine effect, never a user
    /// command).
    AgentRespawned { run: RunId },
    /// An agent was reaped (the terminal effect of a user `Halt`).
    AgentReaped { run: RunId },

    // ── Phase 2: entity-lifecycle activity events (populate the write model) ───────────────────────
    /// A project was created under a workspace, with the repository location it orchestrates
    /// (`default_branch` is the **resolved** value — the seam fills the documented `main` default).
    /// The autonomy posture does NOT ride creation: config files are the source of truth for
    /// settings — the loader's [`Self::ProjectConfigResolved`] follows in the total order.
    ProjectCreated {
        project: ProjectId,
        workspace: WorkspaceId,
        name: String,
        repo_path: String,
        worktree_root: String,
        default_branch: String,
    },
    /// The loader resolved a project's `.orc/config` (at creation, at boot, or on an explicit
    /// re-resolve) — the **one home for posture**: the project row's `autonomy` column is updated in
    /// the same transaction (an honest projection of resolved config), the activity log records
    /// every resolution, and boot replay is safe by construction (resolutions follow creation in the
    /// total order; no `CreateProject` carrier exists to fight it).
    ProjectConfigResolved {
        project: ProjectId,
        posture: AutonomyPosture,
    },
    /// A goal was created on its own branch off the project's default branch, carrying its
    /// optional per-goal involve overrides.
    GoalCreated {
        goal: GoalId,
        project: ProjectId,
        name: String,
        branch: String,
        phase: LifecyclePhase,
        involve: InvolveOverrides,
        /// The board's **planning seed** (the user's direction or pasted plan), carried distinct
        /// from `name` and persisted on the goal row. `None` is the valid Draft state.
        planning_seed: Option<String>,
    },
    /// A bead (work item) was created under a goal, carrying its work detail.
    BeadCreated {
        bead: BeadId,
        goal: GoalId,
        project: ProjectId,
        title: String,
        description: String,
        acceptance_criteria: String,
    },
    /// A goal advanced to a lifecycle phase.
    GoalPhaseSet { goal: GoalId, phase: LifecyclePhase },
    /// A dependency edge `bead → depends_on` was added to the (acyclic) work graph.
    BeadDependencyAdded { bead: BeadId, depends_on: BeadId },
    /// A bead's assignee (the run working it) was set or cleared.
    BeadAssigned { bead: BeadId, run: Option<RunId> },
    /// A bead's domain status was set, carrying the **round-bearing** `DomainStatus` (so
    /// `Reviewing{round}` — "REVIEWING · R2" — survives to the wire; the round is engine-owned).
    BeadStatusSet { bead: BeadId, status: DomainStatus },
    /// A condition was emitted onto an entity (persisted open with its resolution key). `cause` is the
    /// typed reason (3c) — `Some(Budget)` for a budget `Escalation`, `None` where the kind is the reason.
    ConditionEmitted {
        condition: ConditionId,
        kind: ConditionKind,
        on: EntityRef,
        detail: Option<String>,
        cause: Option<ConditionCause>,
    },
    /// A condition was resolved — the `RESOLVED` log entry, naming its resolution key
    /// `(trigger, on)`. `RESOLVED` is never a condition row or a 10th kind, only this log entry.
    ConditionResolved {
        trigger: AutoResolveTrigger,
        on: EntityRef,
    },
    /// A gate was withheld on an entity (persisted open; at most one per entity) — the durable
    /// record a withheld gate survives a restart through.
    GateWithheld { kind: GateKind, on: EntityRef },
    /// A withheld gate was released on an entity (the generic `Approve` release).
    GateReleased { kind: GateKind, on: EntityRef },

    // ── UI read-projection live deltas (add-ui-read-projections) ───────────────────────────────────
    /// Spend rolled up for a scope changed — the **spend-only** cost meter delta, emitted on a bounded
    /// low cadence (~10s, never per-token). Carries the rolled-up `CostFigure` (spend + tokens, honest
    /// availability union); the near-static **cap/threshold ride the `Cost{scope}` query result**, not
    /// this high-frequency stream. Emitted for project/goal/bead scope (workspace cost is query-only).
    CostUpdated { scope: EntityRef, spend: CostFigure },
    /// A goal's plan artifact was (re)written — emitted **after** the artifact write completes (so a
    /// folding client never references an unreadable artifact), carrying the structured plan (the
    /// client renders `plan.md` from it).
    PlanRevised { goal: GoalId, plan: Plan },
    /// A reviewer returned a verdict on an entity (bead dev-review or goal review) in round `round` —
    /// the Session "Changes requested · round N" line. Lifts `ReviewVerdict` from a marker-only payload
    /// to the wire (only its folded consequences crossed before).
    ReviewVerdictReached {
        on: EntityRef,
        verdict: ReviewVerdict,
        round: u32,
    },
}

/// The unit discriminant of [`EventKind`], for exhaustiveness checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum EventTag {
    DaemonReady,
    AgentSpawned,
    AgentOutput,
    AgentRunStateChanged,
    AgentAwaitingInput,
    AgentRespawned,
    AgentReaped,
    ProjectCreated,
    ProjectConfigResolved,
    GoalCreated,
    BeadCreated,
    GoalPhaseSet,
    BeadDependencyAdded,
    BeadAssigned,
    BeadStatusSet,
    ConditionEmitted,
    ConditionResolved,
    GateWithheld,
    GateReleased,
    CostUpdated,
    PlanRevised,
    ReviewVerdictReached,
}

impl EventKind {
    /// Exhaustive match (no catch-all).
    pub const fn tag(&self) -> EventTag {
        match self {
            EventKind::DaemonReady { .. } => EventTag::DaemonReady,
            EventKind::AgentSpawned { .. } => EventTag::AgentSpawned,
            EventKind::AgentOutput { .. } => EventTag::AgentOutput,
            EventKind::AgentRunStateChanged { .. } => EventTag::AgentRunStateChanged,
            EventKind::AgentAwaitingInput { .. } => EventTag::AgentAwaitingInput,
            EventKind::AgentRespawned { .. } => EventTag::AgentRespawned,
            EventKind::AgentReaped { .. } => EventTag::AgentReaped,
            EventKind::ProjectCreated { .. } => EventTag::ProjectCreated,
            EventKind::ProjectConfigResolved { .. } => EventTag::ProjectConfigResolved,
            EventKind::GoalCreated { .. } => EventTag::GoalCreated,
            EventKind::BeadCreated { .. } => EventTag::BeadCreated,
            EventKind::GoalPhaseSet { .. } => EventTag::GoalPhaseSet,
            EventKind::BeadDependencyAdded { .. } => EventTag::BeadDependencyAdded,
            EventKind::BeadAssigned { .. } => EventTag::BeadAssigned,
            EventKind::BeadStatusSet { .. } => EventTag::BeadStatusSet,
            EventKind::ConditionEmitted { .. } => EventTag::ConditionEmitted,
            EventKind::ConditionResolved { .. } => EventTag::ConditionResolved,
            EventKind::GateWithheld { .. } => EventTag::GateWithheld,
            EventKind::GateReleased { .. } => EventTag::GateReleased,
            EventKind::CostUpdated { .. } => EventTag::CostUpdated,
            EventKind::PlanRevised { .. } => EventTag::PlanRevised,
            EventKind::ReviewVerdictReached { .. } => EventTag::ReviewVerdictReached,
        }
    }
}

impl EventTag {
    pub const ALL: [EventTag; 22] = [
        EventTag::DaemonReady,
        EventTag::AgentSpawned,
        EventTag::AgentOutput,
        EventTag::AgentRunStateChanged,
        EventTag::AgentAwaitingInput,
        EventTag::AgentRespawned,
        EventTag::AgentReaped,
        EventTag::ProjectCreated,
        EventTag::ProjectConfigResolved,
        EventTag::GoalCreated,
        EventTag::BeadCreated,
        EventTag::GoalPhaseSet,
        EventTag::BeadDependencyAdded,
        EventTag::BeadAssigned,
        EventTag::BeadStatusSet,
        EventTag::ConditionEmitted,
        EventTag::ConditionResolved,
        EventTag::GateWithheld,
        EventTag::GateReleased,
        EventTag::CostUpdated,
        EventTag::PlanRevised,
        EventTag::ReviewVerdictReached,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples() -> Vec<EventKind> {
        vec![
            EventKind::DaemonReady {
                version: "0.0.0".into(),
            },
            EventKind::AgentSpawned {
                run: RunId::new("r1"),
                role: AgentRole::Engineer,
                harness: Harness::Fake,
            },
            EventKind::AgentOutput {
                run: RunId::new("r1"),
                bytes: TerminalBytes::from_utf8_lossy(b"hello"),
            },
            EventKind::AgentRunStateChanged {
                run: RunId::new("r1"),
                run_state: RunState::Working,
            },
            EventKind::AgentAwaitingInput {
                run: RunId::new("r1"),
                detail: AwaitingDetail::Permission,
            },
            EventKind::AgentRespawned {
                run: RunId::new("r1"),
            },
            EventKind::AgentReaped {
                run: RunId::new("r1"),
            },
            EventKind::ProjectCreated {
                project: ProjectId::new("p1"),
                workspace: WorkspaceId::new("w1"),
                name: "orc".into(),
                repo_path: "/repos/orc".into(),
                worktree_root: "/repos/orc-worktrees".into(),
                default_branch: "main".into(),
            },
            EventKind::ProjectConfigResolved {
                project: ProjectId::new("p1"),
                posture: AutonomyPosture::Yolo,
            },
            EventKind::GoalCreated {
                goal: GoalId::new("g1"),
                project: ProjectId::new("p1"),
                name: "fix-auth".into(),
                branch: "goal/fix-auth".into(),
                phase: LifecyclePhase::Build,
                involve: InvolveOverrides::default(),
                planning_seed: Some("critique this plan: …".into()),
            },
            EventKind::BeadCreated {
                bead: BeadId::new("b1"),
                goal: GoalId::new("g1"),
                project: ProjectId::new("p1"),
                title: "wire it up".into(),
                description: "wire the seam".into(),
                acceptance_criteria: "it spawns".into(),
            },
            EventKind::GoalPhaseSet {
                goal: GoalId::new("g1"),
                phase: LifecyclePhase::Review,
            },
            EventKind::BeadDependencyAdded {
                bead: BeadId::new("b2"),
                depends_on: BeadId::new("b1"),
            },
            EventKind::BeadAssigned {
                bead: BeadId::new("b1"),
                run: Some(RunId::new("r1")),
            },
            EventKind::BeadStatusSet {
                bead: BeadId::new("b1"),
                status: DomainStatus::Reviewing { round: 2 },
            },
            EventKind::ConditionEmitted {
                condition: ConditionId::new("c1"),
                kind: ConditionKind::Question,
                on: EntityRef::Bead(BeadId::new("b1")),
                detail: Some("which db?".into()),
                cause: None,
            },
            EventKind::ConditionResolved {
                trigger: AutoResolveTrigger::AnswerProvided,
                on: EntityRef::Bead(BeadId::new("b1")),
            },
            EventKind::GateWithheld {
                kind: GateKind::Merge,
                on: EntityRef::Bead(BeadId::new("b1")),
            },
            EventKind::GateReleased {
                kind: GateKind::Delivery,
                on: EntityRef::Goal(GoalId::new("g1")),
            },
            EventKind::CostUpdated {
                scope: EntityRef::Project(ProjectId::new("p1")),
                spend: CostFigure::Known {
                    cost_usd: 4.2,
                    tokens: 4200,
                },
            },
            EventKind::PlanRevised {
                goal: GoalId::new("g1"),
                plan: Plan {
                    version: 1,
                    mode: PlanMode::Draft,
                    beads: vec![],
                    decision_points: vec![],
                },
            },
            EventKind::ReviewVerdictReached {
                on: EntityRef::Bead(BeadId::new("b1")),
                verdict: ReviewVerdict::ChangesRequested {
                    feedback: "add tests".into(),
                },
                round: 1,
            },
        ]
    }

    #[test]
    fn every_event_round_trips_and_tags() {
        let kinds = samples();
        assert_eq!(kinds.len(), EventTag::ALL.len());
        for e in kinds {
            let json = serde_json::to_string(&e).unwrap();
            assert!(json.contains(r#""event":"#), "tagged: {json}");
            assert_eq!(serde_json::from_str::<EventKind>(&json).unwrap(), e);
            assert!(EventTag::ALL.contains(&e.tag()));
        }
    }

    #[test]
    fn unknown_event_never_defaults() {
        assert!(serde_json::from_str::<EventKind>(r#"{"event":"Telepathy"}"#).is_err());
    }
}
