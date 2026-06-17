//! The **orchestration sub-fold** — the typed, pure policy that reifies the v1 markdown control plane:
//! the configurable phase lifecycle, dispatch, the bounded review loop, gates + the non-bypassable
//! safety net, the conflict-resolver, and delivery. It folds worker signals + Phase-2 activity events +
//! review verdicts + git outcomes into Phase-2 commands the shell executes — **zero I/O**.
//!
//! It maintains a CQRS-lite **read model** (projects/goals/beads + open conditions) over the same
//! ordered activity stream the store writes, so its view agrees with the authoritative columns by
//! construction (the review-round counter is read authoritative-on-event, never recomputed here).
//!
//! Both supervision tiers (engineer↔captain, captain↔project) run from the **one** parametric protocol:
//! a worker signal is keyed only by the entity it inhabits, and the tier is derived from that entity's
//! kind — there is no per-tier code path (ADR-004).
//!
//! ## Module layout (the per-aggregate sub-folds, ADR-005/Fowler's decomposition)
//!
//! This file (`mod`) holds the **shared core** every sub-fold reasons over: the read-model state
//! structs ([`OrchestrationState`] + its `ProjectOrch`/`GoalOrch`/`BeadOrch` projections), the single
//! safety-net chokepoint, the Phase-2 command builders, and the cross-cutting helpers (config/involve/
//! brief composition). Because the per-aggregate modules are **descendants** of this one, they read its
//! private state + helpers directly — no field-visibility leak escapes the `orchestration` tree. Each
//! aggregate's fold lives in its own module:
//! - [`read_model`] — the activity → read-model fold + the data-driven on-entry phase action.
//! - [`worker`] — the keystone `WorkerSignal` ingestion (both tiers from one definition).
//! - [`review`] — the bounded, round-bound dev/goal review loop.
//! - [`dispatch`] — ready-set dispatch under the per-project worker cap.
//! - [`merge`] — git ff-merge / rebase / conflict-resolver outcomes.
//! - [`delivery`] — goal completion + the delivery handler.
//! - [`gates`] — the generic gate release (`approve`), down-channel `resume`, and the Dead/budget
//!   safety-net entrypoints.
//! - [`hydration`] — the restart rebuild (data at the edge; the fold stays pure).
//! - [`board`] — the co-planning Architecture Board aggregate (Phase 3b).

use std::collections::BTreeMap;

use orc_protocol::domain::{
    AgentCommand, AgentRole, AutoResolveTrigger, BeadId, CommandKind, ConditionCause,
    ConditionKind, DomainStatusKind, EntityCommand, EntityRef, GateKind, GoalId, InvolveChoice,
    InvolveOverrides, LifecyclePhase, Plan, ProjectId, RunId, WorkspaceId,
};

use crate::config::{Hook, InvolveGate, OrchestrationConfig};
use crate::fold::EngineCommand;
use crate::phase_action::InvolveMoment;

mod board;
mod delivery;
mod dispatch;
mod gates;
mod hydration;
mod merge;
mod read_model;
mod review;
mod worker;

// The public sub-fold entrypoints — the fold ingress (`crate::fold`) dispatches `EngineEvent` arms to
// these by their `orchestration::*` path; the names are unchanged from the pre-decomposition module.
pub use board::{board_launched, board_member_ended, plan_edited, plan_synthesized};
pub use dispatch::ready;
pub use gates::{agent_dead, approve, budget_cleared, budget_exceeded, resume};
pub use hydration::{HydratedBead, HydratedGoal, Hydration};
pub use merge::{merge_outcome, rebased};
pub use read_model::activity;
pub use review::reviewed;
pub use worker::worker;

/// One project's orchestration state: its resolved config (posture/gates/NL-hooks) + the set of open
/// conditions (a read model of the deployed condition table, folded from activity).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectOrch {
    pub(crate) config: OrchestrationConfig,
    /// The workspace this project belongs to (learned from `ProjectCreated`/hydration) — so the
    /// budget circuit-breaker (3c) can check a **workspace**-scoped budget escalation against a
    /// project's `ready()`, not only a project-scoped one.
    pub(crate) workspace: WorkspaceId,
    /// Open conditions as `(kind, entity)` keys — the projection that lets the fold avoid re-emitting an
    /// already-open condition (the same dedupe the store enforces; never a bespoke counter). A small
    /// per-project list (neither key implements `Ord`, so not a set).
    pub(crate) open: Vec<(ConditionKind, EntityRef)>,
    /// Withheld gates as `(kind, entity)` keys — the **durable** projection of the `withheld_gate`
    /// table (folded from `GateWithheld`/`GateReleased`), the gates-as-data replacement for the two
    /// deployed in-memory booleans. **At most one withheld gate per entity** (the store PK enforces
    /// it; the fold mirrors that invariant). `add-restart-and-resume-continuity` rebuilds this from
    /// the durable record.
    pub(crate) withheld: Vec<(GateKind, EntityRef)>,
}

impl ProjectOrch {
    /// A project seeded by the config loader (workspace defaults to the system workspace until
    /// `ProjectCreated`/hydration learns the real one).
    fn new_with_config(config: OrchestrationConfig) -> Self {
        ProjectOrch {
            config,
            workspace: WorkspaceId::new("ws-system"),
            open: Vec::new(),
            withheld: Vec::new(),
        }
    }

    /// A project seeded from an entity event in a known workspace (default config until resolved).
    fn new_in_workspace(workspace: WorkspaceId) -> Self {
        ProjectOrch {
            config: OrchestrationConfig::default(),
            workspace,
            open: Vec::new(),
            withheld: Vec::new(),
        }
    }
}

/// One goal's orchestration state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GoalOrch {
    pub(crate) project: ProjectId,
    /// The goal's human name (from `GoalCreated`) — the brief's goal context (a short label).
    pub(crate) name: String,
    /// The goal's **planning seed** (from `GoalCreated`) — the board's planning input (the user's
    /// direction or pasted plan), **distinct from `name`**. `None` is the valid Draft state; the
    /// co-planning board's mode (`detect_plan_mode`) is auto-detected from this, not the name.
    pub(crate) planning_seed: Option<String>,
    pub(crate) phase: LifecyclePhase,
    /// The per-goal involve overrides (from `GoalCreated`); a present field beats the project
    /// config default at its lifecycle moment.
    pub(crate) involve: InvolveOverrides,
    /// The captain run inhabiting the goal (learned from its signals) — the recipient of the routed
    /// delivery pipeline, when known.
    pub(crate) run: Option<RunId>,
    /// The read-model goal-review round counter — a **projection** of the authoritative
    /// `goal_review.round` column over the same ordered stream (incremented on a non-Review → Review
    /// `GoalPhaseSet` transition, exactly the store's rule), the goal-tier mirror of `BeadOrch`'s
    /// `review_round`. The fold uses it to drop a stale goal verdict and re-base `max_goal_rounds`.
    pub(crate) goal_review_round: u32,
    /// True once the goal reviewer's verdict has passed at the current round while a `GoalReview`
    /// gate is still withheld — the verdict half of the composed goal-review gate (Deliver advances
    /// only when BOTH this and the human approval clear). Reset on each new review round.
    pub(crate) goal_review_verdict_passed: bool,
    /// True once GOAL_COMPLETE has fired (so completion is emitted exactly once).
    pub(crate) delivered: bool,
    /// The co-planning board's synthesized plan (3b) — the **held value** decomposition reads (fold
    /// -pure), not a denormalized twin of `plan.json`. `None` until the Captain first presents.
    pub(crate) plan: Option<Plan>,
    /// The **fold-authoritative** plan version (monotonic per goal; mirrors `goal_review_round`),
    /// bumped on each synthesis/edit. `Approve{plan_version}` must name exactly this or it is rejected
    /// as stale.
    pub(crate) plan_version: u32,
    /// The count of live `BoardMember` runs inhabiting this goal (set by `BoardLaunched`, decremented
    /// by `BoardMemberEnded`, zeroed at the present). The unified worker cap sums this across a
    /// project's goals; identity lives at the edge (reaped via `run_binding.role`).
    pub(crate) board_members_live: usize,
}

/// One bead's orchestration state — the read model the fold reasons over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BeadOrch {
    pub(crate) project: ProjectId,
    pub(crate) goal: GoalId,
    pub(crate) title: String,
    /// The bead's work detail (from `BeadCreated`) — the dispatch brief composes it.
    pub(crate) description: String,
    pub(crate) acceptance_criteria: String,
    pub(crate) status: DomainStatusKind,
    /// The engineer run working it (learned from `BeadAssigned`); `None` until dispatched + assigned.
    pub(crate) assignee: Option<RunId>,
    pub(crate) merged: bool,
    /// True from the moment the fold emits `Launch` until the bead is assigned — the in-flight guard
    /// that prevents double-dispatch within a wave before `BeadAssigned` confirms.
    pub(crate) dispatched: bool,
    /// The read-model review-round counter — a **projection** of the authoritative `bead_review`
    /// column over the same ordered activity stream (incremented on a non-Reviewing → Reviewing
    /// transition, exactly the store's rule), never recomputed from anything else. The fold uses it
    /// to **drop** a stale verdict (one whose spawn-bound round ≠ the current round).
    pub(crate) review_round: u32,
    /// True while a conflict-resolver agent is settling this bead's merge (disambiguates a resolver's
    /// signal from the engineer's, by sub-state rather than role). (The merge gate that withholds an
    /// approved bead's ff-merge is now durable data — a `GateKind::Merge` withheld gate — not a bool.)
    pub(crate) resolving_conflict: bool,
}

/// The folded orchestration state — projects/goals/beads + per-project open-condition projections.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OrchestrationState {
    pub(crate) projects: BTreeMap<ProjectId, ProjectOrch>,
    pub(crate) goals: BTreeMap<GoalId, GoalOrch>,
    pub(crate) beads: BTreeMap<BeadId, BeadOrch>,
    /// The entity **scopes** with an open budget `Escalation` (3c) — the cross-cutting projection of
    /// `Escalation{cause:Budget}` conditions (a Project or a Workspace), folded from `ConditionEmitted`/
    /// `ConditionResolved` and rehydrated at boot. The `ready()` circuit-breaker consults it: while a
    /// scope is paused, dispatch emits no new launches for it. **The open condition IS the pause** (no
    /// boolean); it survives a restart by construction.
    pub(crate) open_budget_scopes: Vec<EntityRef>,
}

impl OrchestrationState {
    /// Seed/replace a project's resolved config — the loader's `OrchestrationConfig` slice, resolved
    /// by the shell from `{project}/.orc/config` > `{project}/.orc/config.local` > the root/global
    /// defaults (at project creation, at boot, and on an explicit re-resolve). NL hooks are opaque
    /// here — the fold only routes them; config enters the fold as **data**, never file I/O.
    pub fn configure(&mut self, project: ProjectId, config: OrchestrationConfig) {
        match self.projects.get_mut(&project) {
            // Preserve the learned workspace (configure is the config seed; `ProjectCreated`/hydration
            // sets the real workspace) — re-resolving config never clobbers it.
            Some(p) => p.config = config,
            None => {
                self.projects
                    .insert(project, ProjectOrch::new_with_config(config));
            }
        }
    }

    /// The resolved config for a project (the documented v1 defaults until the loader seeds it).
    pub(crate) fn config(&self, project: &ProjectId) -> OrchestrationConfig {
        self.projects
            .get(project)
            .map(|p| p.config.clone())
            .unwrap_or_default()
    }

    /// Whether a condition of `kind` is open on `on` (the read-model dedupe — same as the store's guard).
    pub(crate) fn is_open(&self, project: &ProjectId, kind: ConditionKind, on: &EntityRef) -> bool {
        self.projects
            .get(project)
            .is_some_and(|p| p.open.iter().any(|(k, e)| *k == kind && e == on))
    }

    /// The gate kind withheld on `on` (at most one per entity), or `None` — the gates-as-data analog
    /// of [`Self::is_open`].
    pub(crate) fn withheld_gate(&self, project: &ProjectId, on: &EntityRef) -> Option<GateKind> {
        self.projects
            .get(project)
            .and_then(|p| p.withheld.iter().find(|(_, e)| e == on).map(|(k, _)| *k))
    }

    /// Whether a gate is withheld on an entity (for assertions/inspection).
    pub fn gate_withheld(&self, project: &ProjectId, on: &EntityRef) -> Option<GateKind> {
        self.withheld_gate(project, on)
    }

    // ── Inspection helpers (for tests/assertions) ────────────────────────────────────────────────
    /// A bead's domain status, if known.
    pub fn bead_status(&self, bead: &BeadId) -> Option<DomainStatusKind> {
        self.beads.get(bead).map(|b| b.status)
    }
    /// A bead's read-model review round (the projection of the authoritative column), if known.
    pub fn bead_review_round(&self, bead: &BeadId) -> Option<u32> {
        self.beads.get(bead).map(|b| b.review_round)
    }
    /// A goal's current lifecycle phase, if known.
    pub fn goal_phase(&self, goal: &GoalId) -> Option<LifecyclePhase> {
        self.goals.get(goal).map(|g| g.phase)
    }
    /// A goal's bound run — the **Captain** (`execute_delivery`'s recipient), bound by role. For
    /// assertions/inspection.
    pub fn goal_run(&self, goal: &GoalId) -> Option<RunId> {
        self.goals.get(goal).and_then(|g| g.run.clone())
    }
    /// A goal's human name — a short display label (no longer overloaded as the planning seed).
    pub fn goal_name(&self, goal: &GoalId) -> Option<String> {
        self.goals.get(goal).map(|g| g.name.clone())
    }
    /// A goal's **planning seed** (BF-2) — the board's planning input (direction or pasted plan),
    /// distinct from the name. `None` ⇒ the valid Draft state; `launch_roster` reads this (not the
    /// name) and `detect_plan_mode` keys off it.
    pub fn planning_seed(&self, goal: &GoalId) -> Option<String> {
        self.goals.get(goal).and_then(|g| g.planning_seed.clone())
    }
    /// Whether a condition is open on an entity (for assertions).
    pub fn condition_open(&self, project: &ProjectId, kind: ConditionKind, on: &EntityRef) -> bool {
        self.is_open(project, kind, on)
    }
    /// A bead's assignee (for assertions/reconcile).
    pub fn bead_assignee(&self, bead: &BeadId) -> Option<RunId> {
        self.beads.get(bead).and_then(|b| b.assignee.clone())
    }
    /// Whether a bead is dispatched (the in-flight guard; for assertions/reconcile).
    pub fn bead_dispatched(&self, bead: &BeadId) -> bool {
        self.beads.get(bead).is_some_and(|b| b.dispatched)
    }
    /// A bead's goal (for the fleet reconcile's re-provisioning).
    pub fn bead_goal(&self, bead: &BeadId) -> Option<GoalId> {
        self.beads.get(bead).map(|b| b.goal.clone())
    }
    /// A goal's read-model goal-review round (the projection of the authoritative column).
    pub fn goal_review_round(&self, goal: &GoalId) -> Option<u32> {
        self.goals.get(goal).map(|g| g.goal_review_round)
    }

    /// How many board members the edge may admit for a goal's project right now: the per-project
    /// worker cap minus the **unified** active-run count (engineers + already-live board members), so
    /// the co-planning board converges over only the admitted subset when the roster exceeds capacity
    /// (3b's cap-subset promise, computed where the cap + counts live — the fold).
    pub fn board_launch_budget(&self, project: &ProjectId) -> usize {
        let cap = config_for(self, project).max_workers as usize;
        cap.saturating_sub(dispatch::active_runs(self, project))
    }

    /// The harness a project's runs launch on (the resolved `OrchestrationConfig` slice) — the edge
    /// reads it to launch board members on the same harness the fold launches engineers on.
    pub fn project_harness(&self, project: &ProjectId) -> orc_protocol::domain::Harness {
        config_for(self, project).harness
    }

    /// Whether new dispatch is **budget-paused** for a project (3c): an open `Escalation{cause:Budget}`
    /// on the project **or** its workspace. The `ready()` circuit-breaker consults this before the
    /// per-bead slot loop — composing with M2's per-bead `GateKind::Dispatch` withhold (orthogonal).
    pub(crate) fn budget_paused(&self, project: &ProjectId) -> bool {
        let on_project = EntityRef::Project(project.clone());
        let on_workspace = self
            .projects
            .get(project)
            .map(|p| EntityRef::Workspace(p.workspace.clone()));
        self.open_budget_scopes
            .iter()
            .any(|s| *s == on_project || Some(s) == on_workspace.as_ref())
    }

    /// Whether a budget escalation is open on a scope (for assertions/inspection).
    pub fn budget_scope_open(&self, on: &EntityRef) -> bool {
        self.open_budget_scopes.contains(on)
    }

    /// Fold a `ConditionEmitted` into the budget-scope projection: an `Escalation{cause:Budget}` opens
    /// the scope (idempotent). Other conditions are irrelevant to the circuit-breaker.
    pub(crate) fn note_condition_emitted(
        &mut self,
        kind: ConditionKind,
        on: &EntityRef,
        cause: Option<ConditionCause>,
    ) {
        if kind == ConditionKind::Escalation
            && cause == Some(ConditionCause::Budget)
            && !self.open_budget_scopes.contains(on)
        {
            self.open_budget_scopes.push(on.clone());
        }
    }

    /// Fold a `ConditionResolved` into the budget-scope projection: an `EscalationHandled` on a scope
    /// clears its budget pause (the autonomous `BudgetCleared` un-pause resolves via this trigger).
    pub(crate) fn note_condition_resolved(&mut self, trigger: AutoResolveTrigger, on: &EntityRef) {
        if trigger == AutoResolveTrigger::EscalationHandled {
            self.open_budget_scopes.retain(|s| s != on);
        }
    }
}

// ── The single safety-net chokepoint ─────────────────────────────────────────────────────────────────

/// What tripped the hard safety net. Every escalation path on earth converges here — there is no
/// second escalation route, and **no posture suppresses it** (the function takes no posture).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SafetyTrigger {
    /// A worker cannot proceed (surfaces `BLOCKED`).
    Blocked { reason: String },
    /// A worker needs an answer (surfaces `QUESTION`).
    Question { text: String },
    /// Review rounds exhausted (surfaces `ESCALATION`).
    MaxRounds,
    /// A conflict the resolver could not settle (surfaces `ESCALATION`).
    ConflictUnsettled,
    /// An out-of-scope discovery needing a human call (surfaces `ESCALATION`).
    OutOfScope { detail: String },
    /// A Dead (respawn-exhausted) worker (surfaces `ESCALATION`; never auto-torn-down).
    Dead,
    /// A budget-cap crossing from cost (3c), entering through the same chokepoint (surfaces `ESCALATION`).
    Budget,
}

/// **The one escalation chokepoint.** Maps every safety trigger to its surfacing condition — always,
/// regardless of autonomy posture (the parameter is absent by design). Exhaustive over [`SafetyTrigger`]
/// (no catch-all): a new trigger must be mapped here, so nothing can escalate around the net.
pub(crate) fn safety_net(
    project: &ProjectId,
    on: &EntityRef,
    trigger: SafetyTrigger,
) -> Vec<EngineCommand> {
    // Map the engine-internal trigger to (surfacing kind, typed cause, detail). The **cause** (3c) is
    // the wire/store projection of the trigger — `Escalation`s now record *why* (e.g. `Budget`), not
    // just a detail string; `Blocked`/`Question` carry no cause (the kind is the reason).
    let (kind, cause, detail) = match trigger {
        SafetyTrigger::Blocked { reason } => (ConditionKind::Blocked, None, Some(reason)),
        SafetyTrigger::Question { text } => (ConditionKind::Question, None, Some(text)),
        SafetyTrigger::MaxRounds => (
            ConditionKind::Escalation,
            Some(ConditionCause::MaxRounds),
            Some("review rounds exhausted".to_owned()),
        ),
        SafetyTrigger::ConflictUnsettled => (
            ConditionKind::Escalation,
            Some(ConditionCause::ConflictUnsettled),
            Some("merge conflict could not be settled".to_owned()),
        ),
        SafetyTrigger::OutOfScope { detail } => (
            ConditionKind::Escalation,
            Some(ConditionCause::OutOfScope),
            Some(detail),
        ),
        SafetyTrigger::Dead => (
            ConditionKind::Escalation,
            Some(ConditionCause::Dead),
            Some("worker exhausted its respawns (Dead)".to_owned()),
        ),
        SafetyTrigger::Budget => (
            ConditionKind::Escalation,
            Some(ConditionCause::Budget),
            Some("budget cap exceeded".to_owned()),
        ),
    };
    vec![emit_condition_caused(
        project,
        kind,
        on.clone(),
        detail,
        cause,
    )]
}

// ── Phase-2 command builders (the fold emits these; the shell executes via the seam) ──────────────────

pub(crate) fn emit_condition(
    project: &ProjectId,
    kind: ConditionKind,
    on: EntityRef,
    detail: Option<String>,
) -> EngineCommand {
    emit_condition_caused(project, kind, on, detail, None)
}

/// Emit a condition carrying its **typed cause** (3c) — used by the safety-net chokepoint so an
/// `Escalation` records *why* (e.g. `Budget`), not just a detail string. The ordinary `emit_condition`
/// path carries `None` (the kind is the reason).
pub(crate) fn emit_condition_caused(
    project: &ProjectId,
    kind: ConditionKind,
    on: EntityRef,
    detail: Option<String>,
    cause: Option<ConditionCause>,
) -> EngineCommand {
    EngineCommand::Domain(CommandKind::Entity(EntityCommand::EmitCondition {
        project: project.clone(),
        kind,
        on,
        detail,
        cause,
    }))
}

pub(crate) fn resolve_condition(
    project: &ProjectId,
    trigger: AutoResolveTrigger,
    on: EntityRef,
) -> EngineCommand {
    EngineCommand::Domain(CommandKind::Entity(EntityCommand::ResolveCondition {
        project: project.clone(),
        trigger,
        on,
    }))
}

fn withhold_gate_cmd(project: &ProjectId, kind: GateKind, on: EntityRef) -> EngineCommand {
    EngineCommand::Domain(CommandKind::Entity(EntityCommand::WithholdGate {
        project: project.clone(),
        kind,
        on,
    }))
}

fn release_gate_cmd(project: &ProjectId, kind: GateKind, on: EntityRef) -> EngineCommand {
    EngineCommand::Domain(CommandKind::Entity(EntityCommand::ReleaseGate {
        project: project.clone(),
        kind,
        on,
    }))
}

/// Withhold a gate on an entity (idempotent — a no-op if already withheld), surfacing its paired
/// user-facing condition where it has one (GoalReview → GOAL_REVIEW, Delivery → DELIVERY). The
/// durable record is written through the seam; the fold's `withheld`/`open` projections update on
/// fold-back. Mirrors the conditions-as-data discipline.
pub(crate) fn withhold(
    orch: &OrchestrationState,
    project: &ProjectId,
    kind: GateKind,
    on: &EntityRef,
) -> Vec<EngineCommand> {
    if orch.withheld_gate(project, on).is_some() {
        return vec![];
    }
    let mut cmds = vec![withhold_gate_cmd(project, kind, on.clone())];
    if let Some(cond) = kind.paired_condition() {
        if !orch.is_open(project, cond, on) {
            cmds.push(emit_condition(project, cond, on.clone(), None));
        }
    }
    cmds
}

/// Release a withheld gate of a known kind on an entity AND resolve its paired condition via the
/// descriptor's auto-resolve trigger (the leak fix — a released gate never strands an open
/// condition). The caller decides the gated effect.
pub(crate) fn release_gate_cmds(
    project: &ProjectId,
    kind: GateKind,
    on: &EntityRef,
) -> Vec<EngineCommand> {
    let mut cmds = vec![release_gate_cmd(project, kind, on.clone())];
    if let Some(cond) = kind.paired_condition() {
        cmds.push(resolve_condition(
            project,
            cond.descriptor().auto_resolve_on,
            on.clone(),
        ));
    }
    cmds
}

pub(crate) fn set_bead_status(
    project: &ProjectId,
    bead: &BeadId,
    status: DomainStatusKind,
) -> EngineCommand {
    EngineCommand::Domain(CommandKind::Entity(EntityCommand::SetBeadStatus {
        project: project.clone(),
        bead: bead.clone(),
        status,
    }))
}

pub(crate) fn set_goal_phase(
    project: &ProjectId,
    goal: &GoalId,
    phase: LifecyclePhase,
) -> EngineCommand {
    EngineCommand::Domain(CommandKind::Entity(EntityCommand::SetGoalPhase {
        project: project.clone(),
        goal: goal.clone(),
        phase,
    }))
}

pub(crate) fn create_bead(
    project: &ProjectId,
    goal: &GoalId,
    title: String,
    description: String,
) -> EngineCommand {
    EngineCommand::Domain(CommandKind::Entity(EntityCommand::CreateBead {
        project: project.clone(),
        goal: goal.clone(),
        title,
        description,
        // Fold-created beads (discoveries, correctives) carry no acceptance criteria of their own;
        // 3b's decomposition is what authors them.
        acceptance_criteria: String::new(),
    }))
}

pub(crate) fn launch(
    harness: orc_protocol::domain::Harness,
    role: AgentRole,
    inhabits: EntityRef,
    label: String,
    kickoff: Option<String>,
) -> EngineCommand {
    EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::Launch {
        harness,
        role,
        inhabits,
        label,
        // The fold launches by role; 3b's per-member disciplines ride `PersonaRef::Named` later.
        persona: orc_protocol::domain::PersonaRef::Role(role),
        kickoff,
    }))
}

pub(crate) fn send_prompt(run: &RunId, text: String) -> EngineCommand {
    EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::SendPrompt {
        run: run.clone(),
        text,
    }))
}

// ── Shared helpers ────────────────────────────────────────────────────────────────────────────────────

pub(crate) fn config_for(orch: &OrchestrationState, project: &ProjectId) -> OrchestrationConfig {
    orch.config(project)
}

/// The **one exhaustive involve-gate accessor** (no per-moment match arms scattered through the
/// fold): resolve the gate at a lifecycle moment, a per-goal override beating the project default
/// (the typed `InvolveChoice` maps onto the engine's `InvolveGate` — pure data, the fold parses
/// nothing).
pub(crate) fn involve_for_moment(
    moment: InvolveMoment,
    involve: &InvolveOverrides,
    config: &OrchestrationConfig,
) -> InvolveGate {
    match moment {
        InvolveMoment::Plan => involve_gate(involve.plan.as_ref(), &config.involve_in_plan),
        InvolveMoment::GoalReview => {
            involve_gate(involve.goal_review.as_ref(), &config.involve_in_goal_review)
        }
        InvolveMoment::Delivery => {
            involve_gate(involve.delivery.as_ref(), &config.involve_in_delivery)
        }
    }
}

pub(crate) fn involve_gate(choice: Option<&InvolveChoice>, default: &InvolveGate) -> InvolveGate {
    match choice {
        None => default.clone(),
        Some(InvolveChoice::Always) => InvolveGate::Always,
        Some(InvolveChoice::Never) => InvolveGate::Never,
        Some(InvolveChoice::Conditional { condition }) => {
            // A blank carried condition has nothing to evaluate — pause-safe Always (the default
            // posture of an un-evaluable gate), never an empty Hook (meaningful emptiness is banned).
            match Hook::new(condition.clone()) {
                Some(hook) => InvolveGate::Conditional(hook),
                None => InvolveGate::Always,
            }
        }
    }
}

pub(crate) fn status_of(orch: &OrchestrationState, on: &EntityRef) -> Option<DomainStatusKind> {
    match on {
        EntityRef::Bead(b) => orch.beads.get(b).map(|x| x.status),
        _ => None,
    }
}

pub(crate) fn project_of(orch: &OrchestrationState, on: &EntityRef) -> ProjectId {
    match on {
        EntityRef::Project(p) => p.clone(),
        EntityRef::Goal(g) => orch
            .goals
            .get(g)
            .map(|x| x.project.clone())
            .unwrap_or_else(|| ProjectId::new("system")),
        EntityRef::Bead(b) => orch
            .beads
            .get(b)
            .map(|x| x.project.clone())
            .unwrap_or_else(|| ProjectId::new("system")),
        EntityRef::Workspace(_) => ProjectId::new("system"),
    }
}

/// Compose the assignment brief — the bead's full spec (title + description + acceptance
/// criteria) with the goal context and the routed NL hooks (worktree-setup first, then the
/// assignment addendum). Routed verbatim — the engine never parses the hook text.
pub(crate) fn compose_brief(bead: &BeadOrch, goal: &str, config: &OrchestrationConfig) -> String {
    let mut out = String::new();
    if let Some(setup) = &config.worktree_setup {
        out.push_str("## Worktree setup (do this first)\n");
        out.push_str(setup.text());
        out.push_str("\n\n");
    }
    out.push_str(&format!(
        "## Assignment\nGoal: {goal}\nBead: {}\n",
        bead.title
    ));
    if !bead.description.trim().is_empty() {
        out.push_str("\n## Description\n");
        out.push_str(&bead.description);
        out.push('\n');
    }
    if !bead.acceptance_criteria.trim().is_empty() {
        out.push_str("\n## Acceptance criteria\n");
        out.push_str(&bead.acceptance_criteria);
        out.push('\n');
    }
    if let Some(brief) = &config.assignment_brief {
        out.push_str("\n## Project guidance\n");
        out.push_str(brief.text());
        out.push('\n');
    }
    out
}

/// The dev reviewer's brief — the routed `review_instructions` (`None` = the built-in reviewer
/// persona) plus the routed `dev_review_judgment` hook (how the orchestrator judges the reviewer's
/// pass/fail output), the dev-tier mirror of [`goal_review_brief`]. Routed verbatim — never parsed.
pub(crate) fn review_brief(config: &OrchestrationConfig) -> String {
    let mut out = match &config.dev_review {
        Some(instructions) => format!("## Review instructions\n{}", instructions.text()),
        None => {
            "Review the diff for correctness, tests, conventions, edge cases, and scope.".to_owned()
        }
    };
    if let Some(judgment) = &config.dev_review_judgment {
        out.push_str("\n\n## How to determine if the review passed\n");
        out.push_str(judgment.text());
    }
    out
}

/// The goal reviewer's **kickoff** brief — the routed `goal_review` instructions (the goal-tier
/// analog of `review_brief`) plus the `goal_review_judgment` hook (how the orchestrator judges the
/// reviewer's output). Routed verbatim; never `None` (a real reviewer with no kickoff would park).
pub(crate) fn goal_review_brief(config: &OrchestrationConfig) -> String {
    let mut out = match &config.goal_review {
        Some(instructions) => format!("## Goal Review instructions\n{}", instructions.text()),
        None => "Review the whole goal branch for cohesion, completeness, correctness, and scope."
            .to_owned(),
    };
    if let Some(judgment) = &config.goal_review_judgment {
        out.push_str("\n\n## How to determine if the review passed\n");
        out.push_str(judgment.text());
    }
    out
}

/// The Investigate Scout's **kickoff** brief — the built-in investigation instructions (the Scout
/// reads the codebase + goal context the orchestrator does not read itself, records its findings, and
/// signals completion to advance Investigate → Plan). Never `None` (a real scout with no kickoff would
/// park at its prompt). The scout findings become the board's planning context (seeded at the edge).
pub(crate) fn scout_brief() -> String {
    "Investigate this goal's context and the relevant codebase (the orchestrator does not read code \
     itself). Record your findings as the investigation context for the planning board, then signal \
     completion."
        .to_owned()
}

pub(crate) fn feedback_brief(feedback: &str) -> String {
    format!("## Review feedback — address each item, then re-signal for review\n{feedback}")
}

pub(crate) fn delivery_brief(pipeline: &str) -> String {
    format!("## Delivery — execute this pipeline directly (do NOT merge to main)\n{pipeline}")
}

pub(crate) fn corrective_title(feedback: &str) -> String {
    format!("Goal-review corrective work: {feedback}")
}

/// The corrective-bead brief on a ChangesRequested goal verdict — the reviewer's feedback plus the
/// routed `goal_review_feedback` hook (how engineers should address goal-review feedback). Verbatim.
pub(crate) fn corrective_brief(feedback: &str, config: &OrchestrationConfig) -> String {
    let mut out = format!("## Goal-review feedback — address each item\n{feedback}");
    if let Some(hook) = &config.goal_review_feedback {
        out.push_str("\n\n## How to address review feedback\n");
        out.push_str(hook.text());
    }
    out
}
