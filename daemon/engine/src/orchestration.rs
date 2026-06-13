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

use std::collections::BTreeMap;

use orc_protocol::domain::{
    AgentCommand, AgentRole, AutoResolveTrigger, BeadId, CommandKind, ConditionKind,
    DomainStatusKind, EntityCommand, EntityRef, EventKind, FoundKind, GateKind, GoalId,
    InvolveChoice, InvolveOverrides, LifecyclePhase, ProjectId, RunId, WorkerSignal,
};

use crate::config::{Hook, InvolveGate, OrchestrationConfig};
use crate::fold::{EngineCommand, GitOp, MergeAttempt, ReviewVerdict};
use crate::phase_action::{InvolveMoment, PhaseAction};

/// One project's orchestration state: its resolved config (posture/gates/NL-hooks) + the set of open
/// conditions (a read model of the deployed condition table, folded from activity).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ProjectOrch {
    config: OrchestrationConfig,
    /// Open conditions as `(kind, entity)` keys — the projection that lets the fold avoid re-emitting an
    /// already-open condition (the same dedupe the store enforces; never a bespoke counter). A small
    /// per-project list (neither key implements `Ord`, so not a set).
    open: Vec<(ConditionKind, EntityRef)>,
    /// Withheld gates as `(kind, entity)` keys — the **durable** projection of the `withheld_gate`
    /// table (folded from `GateWithheld`/`GateReleased`), the gates-as-data replacement for the two
    /// deployed in-memory booleans. **At most one withheld gate per entity** (the store PK enforces
    /// it; the fold mirrors that invariant). `add-restart-and-resume-continuity` rebuilds this from
    /// the durable record.
    withheld: Vec<(GateKind, EntityRef)>,
}

/// One goal's orchestration state.
#[derive(Debug, Clone, PartialEq, Eq)]
struct GoalOrch {
    project: ProjectId,
    /// The goal's human name (from `GoalCreated`) — the brief's goal context.
    name: String,
    phase: LifecyclePhase,
    /// The per-goal involve overrides (from `GoalCreated`); a present field beats the project
    /// config default at its lifecycle moment.
    involve: InvolveOverrides,
    /// The captain run inhabiting the goal (learned from its signals) — the recipient of the routed
    /// delivery pipeline, when known.
    run: Option<RunId>,
    /// The read-model goal-review round counter — a **projection** of the authoritative
    /// `goal_review.round` column over the same ordered stream (incremented on a non-Review → Review
    /// `GoalPhaseSet` transition, exactly the store's rule), the goal-tier mirror of `BeadOrch`'s
    /// `review_round`. The fold uses it to drop a stale goal verdict and re-base `max_goal_rounds`.
    goal_review_round: u32,
    /// True once the goal reviewer's verdict has passed at the current round while a `GoalReview`
    /// gate is still withheld — the verdict half of the composed goal-review gate (Deliver advances
    /// only when BOTH this and the human approval clear). Reset on each new review round.
    goal_review_verdict_passed: bool,
    /// True once GOAL_COMPLETE has fired (so completion is emitted exactly once).
    delivered: bool,
}

/// One bead's orchestration state — the read model the fold reasons over.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BeadOrch {
    project: ProjectId,
    goal: GoalId,
    title: String,
    /// The bead's work detail (from `BeadCreated`) — the dispatch brief composes it.
    description: String,
    acceptance_criteria: String,
    status: DomainStatusKind,
    /// The engineer run working it (learned from `BeadAssigned`); `None` until dispatched + assigned.
    assignee: Option<RunId>,
    merged: bool,
    /// True from the moment the fold emits `Launch` until the bead is assigned — the in-flight guard
    /// that prevents double-dispatch within a wave before `BeadAssigned` confirms.
    dispatched: bool,
    /// The read-model review-round counter — a **projection** of the authoritative `bead_review`
    /// column over the same ordered activity stream (incremented on a non-Reviewing → Reviewing
    /// transition, exactly the store's rule), never recomputed from anything else. The fold uses it
    /// to **drop** a stale verdict (one whose spawn-bound round ≠ the current round).
    review_round: u32,
    /// True while a conflict-resolver agent is settling this bead's merge (disambiguates a resolver's
    /// signal from the engineer's, by sub-state rather than role). (The merge gate that withholds an
    /// approved bead's ff-merge is now durable data — a `GateKind::Merge` withheld gate — not a bool.)
    resolving_conflict: bool,
}

/// The folded orchestration state — projects/goals/beads + per-project open-condition projections.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OrchestrationState {
    projects: BTreeMap<ProjectId, ProjectOrch>,
    goals: BTreeMap<GoalId, GoalOrch>,
    beads: BTreeMap<BeadId, BeadOrch>,
}

impl OrchestrationState {
    /// Seed/replace a project's resolved config — the loader's `OrchestrationConfig` slice, resolved
    /// by the shell from `{project}/.orc/config` > `{project}/.orc/config.local` > the root/global
    /// defaults (at project creation, at boot, and on an explicit re-resolve). NL hooks are opaque
    /// here — the fold only routes them; config enters the fold as **data**, never file I/O.
    pub fn configure(&mut self, project: ProjectId, config: OrchestrationConfig) {
        match self.projects.get_mut(&project) {
            Some(p) => p.config = config,
            None => {
                self.projects.insert(
                    project,
                    ProjectOrch {
                        config,
                        open: Vec::new(),
                        withheld: Vec::new(),
                    },
                );
            }
        }
    }

    /// The resolved config for a project (the documented v1 defaults until the loader seeds it).
    fn config(&self, project: &ProjectId) -> OrchestrationConfig {
        self.projects
            .get(project)
            .map(|p| p.config.clone())
            .unwrap_or_default()
    }

    /// Whether a condition of `kind` is open on `on` (the read-model dedupe — same as the store's guard).
    fn is_open(&self, project: &ProjectId, kind: ConditionKind, on: &EntityRef) -> bool {
        self.projects
            .get(project)
            .is_some_and(|p| p.open.iter().any(|(k, e)| *k == kind && e == on))
    }

    /// The gate kind withheld on `on` (at most one per entity), or `None` — the gates-as-data analog
    /// of [`Self::is_open`].
    fn withheld_gate(&self, project: &ProjectId, on: &EntityRef) -> Option<GateKind> {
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

    // ── Hydration (the rebuild — data at the edge; the fold stays pure) ───────────────────────────
    //
    // `add-restart-and-resume-continuity` reconstructs the orchestration state at boot from the
    // **durable system of record** (the authoritative columns + open conditions + withheld gates +
    // M2's goal-review round), NOT by replaying the activity log through the live fold. These are
    // plain constructors over typed data the shell reads at the edge — no I/O enters the engine, and
    // they emit no commands (the fold judgment is untouched; hydration only seeds state).

    /// Reconstruct goals/beads + the per-project open-condition and withheld-gate projections from
    /// the durable record. Projects must already be [`configure`](Self::configure)d (the config
    /// slice is re-resolved at boot before hydration). Replaces any existing goals/beads/projections
    /// (a clean rebuild). The fleet-dependent postures a live worker implies (a captain's run, a
    /// resolving conflict, a crash-window assignment) are applied separately by the fleet reconcile.
    pub fn hydrate(&mut self, h: Hydration) {
        for hg in h.goals {
            self.goals.insert(
                hg.id,
                GoalOrch {
                    project: hg.project,
                    name: hg.name,
                    phase: hg.phase,
                    involve: hg.involve,
                    run: hg.run,
                    goal_review_round: hg.goal_review_round,
                    goal_review_verdict_passed: hg.goal_review_verdict_passed,
                    delivered: hg.delivered,
                },
            );
        }
        for hb in h.beads {
            self.beads.insert(
                hb.id,
                BeadOrch {
                    project: hb.project,
                    goal: hb.goal,
                    title: hb.title,
                    description: hb.description,
                    acceptance_criteria: hb.acceptance_criteria,
                    status: hb.status,
                    assignee: hb.assignee,
                    merged: hb.merged,
                    dispatched: hb.dispatched,
                    review_round: hb.review_round,
                    resolving_conflict: hb.resolving_conflict,
                },
            );
        }
        for (project, kind, on) in h.conditions {
            let p = self.projects.entry(project).or_insert_with(|| ProjectOrch {
                config: OrchestrationConfig::default(),
                open: Vec::new(),
                withheld: Vec::new(),
            });
            if !p.open.iter().any(|(k, e)| *k == kind && *e == on) {
                p.open.push((kind, on));
            }
        }
        for (project, kind, on) in h.gates {
            let p = self.projects.entry(project).or_insert_with(|| ProjectOrch {
                config: OrchestrationConfig::default(),
                open: Vec::new(),
                withheld: Vec::new(),
            });
            p.withheld.retain(|(_, e)| *e != on);
            p.withheld.push((kind, on));
        }
    }

    /// Restore a goal's captain run (the delivery-pipeline recipient) — a live captain rediscovered
    /// by the fleet reconcile (the fold normally learns this from the captain's first signal).
    pub fn set_goal_run(&mut self, goal: &GoalId, run: RunId) {
        if let Some(g) = self.goals.get_mut(goal) {
            g.run = Some(run);
        }
    }

    /// Restore a bead's **resolving-conflict** posture — a live conflict-resolver rediscovered by the
    /// fleet reconcile (this state is pure fold-local — set in `merge_outcome` — so it is rebuilt
    /// from the live run's role, not a durable column).
    pub fn set_resolving_conflict(&mut self, bead: &BeadId) {
        if let Some(b) = self.beads.get_mut(bead) {
            b.resolving_conflict = true;
        }
    }
}

/// The typed hydration input — the durable system of record reconstructed as **data** by the shell
/// (no I/O in the engine). Built at boot from the authoritative columns + open conditions + withheld
/// gates; consumed by [`OrchestrationState::hydrate`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hydration {
    pub goals: Vec<HydratedGoal>,
    pub beads: Vec<HydratedBead>,
    /// Open conditions as `(project, kind, entity)` — the `open` projection.
    pub conditions: Vec<(ProjectId, ConditionKind, EntityRef)>,
    /// Withheld gates as `(project, kind, entity)` — the `withheld` projection (M2's durable record).
    pub gates: Vec<(ProjectId, GateKind, EntityRef)>,
}

/// One goal's durable state, reconstructed at boot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HydratedGoal {
    pub id: GoalId,
    pub project: ProjectId,
    pub name: String,
    pub phase: LifecyclePhase,
    pub involve: InvolveOverrides,
    pub goal_review_round: u32,
    pub goal_review_verdict_passed: bool,
    pub delivered: bool,
    pub run: Option<RunId>,
}

/// One bead's durable state, reconstructed at boot. `dispatched` is the in-flight guard (assignee
/// present, or a live engineer the fleet reconcile completes); `resolving_conflict` is restored from
/// a live conflict-resolver, not a durable column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HydratedBead {
    pub id: BeadId,
    pub project: ProjectId,
    pub goal: GoalId,
    pub title: String,
    pub description: String,
    pub acceptance_criteria: String,
    pub status: DomainStatusKind,
    pub assignee: Option<RunId>,
    pub merged: bool,
    pub dispatched: bool,
    pub review_round: u32,
    pub resolving_conflict: bool,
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
fn safety_net(project: &ProjectId, on: &EntityRef, trigger: SafetyTrigger) -> Vec<EngineCommand> {
    let (kind, detail) = match trigger {
        SafetyTrigger::Blocked { reason } => (ConditionKind::Blocked, Some(reason)),
        SafetyTrigger::Question { text } => (ConditionKind::Question, Some(text)),
        SafetyTrigger::MaxRounds => (
            ConditionKind::Escalation,
            Some("review rounds exhausted".to_owned()),
        ),
        SafetyTrigger::ConflictUnsettled => (
            ConditionKind::Escalation,
            Some("merge conflict could not be settled".to_owned()),
        ),
        SafetyTrigger::OutOfScope { detail } => (ConditionKind::Escalation, Some(detail)),
        SafetyTrigger::Dead => (
            ConditionKind::Escalation,
            Some("worker exhausted its respawns (Dead)".to_owned()),
        ),
        SafetyTrigger::Budget => (
            ConditionKind::Escalation,
            Some("budget cap exceeded".to_owned()),
        ),
    };
    vec![emit_condition(project, kind, on.clone(), detail)]
}

// ── Phase-2 command builders (the fold emits these; the shell executes via the seam) ──────────────────

fn emit_condition(
    project: &ProjectId,
    kind: ConditionKind,
    on: EntityRef,
    detail: Option<String>,
) -> EngineCommand {
    EngineCommand::Domain(CommandKind::Entity(EntityCommand::EmitCondition {
        project: project.clone(),
        kind,
        on,
        detail,
    }))
}

fn resolve_condition(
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
fn withhold(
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
fn release_gate_cmds(project: &ProjectId, kind: GateKind, on: &EntityRef) -> Vec<EngineCommand> {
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

fn set_bead_status(project: &ProjectId, bead: &BeadId, status: DomainStatusKind) -> EngineCommand {
    EngineCommand::Domain(CommandKind::Entity(EntityCommand::SetBeadStatus {
        project: project.clone(),
        bead: bead.clone(),
        status,
    }))
}

fn set_goal_phase(project: &ProjectId, goal: &GoalId, phase: LifecyclePhase) -> EngineCommand {
    EngineCommand::Domain(CommandKind::Entity(EntityCommand::SetGoalPhase {
        project: project.clone(),
        goal: goal.clone(),
        phase,
    }))
}

fn create_bead(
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

fn launch(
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

fn send_prompt(run: &RunId, text: String) -> EngineCommand {
    EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::SendPrompt {
        run: run.clone(),
        text,
    }))
}

// ── Read-model fold (Phase-2 activity → orchestration projection) ─────────────────────────────────────

/// Fold one Phase-2 activity event into the orchestration read model, emitting the follow-on policy
/// commands a state change implies (wave dispatch on a completed bead; the on-entry phase action when a
/// goal advances). Exhaustive over [`EventKind`] (no catch-all).
pub fn activity(
    orch: &mut OrchestrationState,
    project: ProjectId,
    event: EventKind,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    match event {
        EventKind::ProjectCreated { project: p, .. } => {
            // A newly-created project starts at the documented defaults; its real resolved config
            // (incl. posture) arrives via `configure` + the `ProjectConfigResolved` activity the
            // loader emits right after creation (and again at boot / on re-resolve).
            orch.projects.entry(p).or_insert_with(|| ProjectOrch {
                config: OrchestrationConfig::default(),
                open: Vec::new(),
                withheld: Vec::new(),
            });
            vec![]
        }
        EventKind::ProjectConfigResolved {
            project: p,
            posture,
        } => {
            // The read-model mirror of the loader's resolution (the full config arrives via
            // `configure`; the activity stream records the posture so replay stays honest).
            let entry = orch.projects.entry(p).or_insert_with(|| ProjectOrch {
                config: OrchestrationConfig::default(),
                open: Vec::new(),
                withheld: Vec::new(),
            });
            entry.config.posture = posture;
            vec![]
        }
        EventKind::GoalCreated {
            goal,
            project: p,
            name,
            phase,
            involve,
            ..
        } => {
            orch.goals.insert(
                goal.clone(),
                GoalOrch {
                    project: p.clone(),
                    name,
                    phase,
                    involve,
                    run: None,
                    goal_review_round: 0,
                    goal_review_verdict_passed: false,
                    delivered: false,
                },
            );
            // Provision the goal branch off the project's default branch on the LIVE path (the
            // shell executes against the real repo; never for a system project — the shell keys
            // off the typed class discriminant).
            vec![EngineCommand::Git(GitOp::CreateGoalBranch {
                project: p,
                goal,
            })]
        }
        EventKind::BeadCreated {
            bead,
            goal,
            project: p,
            title,
            description,
            acceptance_criteria,
        } => {
            orch.beads.insert(
                bead,
                BeadOrch {
                    project: p,
                    goal,
                    title,
                    description,
                    acceptance_criteria,
                    status: DomainStatusKind::Pending,
                    assignee: None,
                    merged: false,
                    dispatched: false,
                    review_round: 0,
                    resolving_conflict: false,
                },
            );
            vec![]
        }
        EventKind::GoalPhaseSet { goal, phase } => {
            if let Some(g) = orch.goals.get_mut(&goal) {
                // Entering Review from a non-Review phase is a new goal-review round — the same rule
                // the store applies to the authoritative `goal_review` column (a projection that
                // agrees by construction). A fresh round resets the composed-gate verdict half.
                if matches!(phase, LifecyclePhase::Review) && g.phase != LifecyclePhase::Review {
                    g.goal_review_round += 1;
                    g.goal_review_verdict_passed = false;
                }
                g.phase = phase;
            }
            on_enter_phase(orch, goal, phase)
        }
        EventKind::BeadDependencyAdded { .. } => vec![],
        EventKind::BeadAssigned { bead, run } => {
            // Mutate the bead first, capturing what the brief needs; the mutable borrow must end before
            // `config_for` (an immutable borrow of `orch`).
            let info = {
                let Some(b) = orch.beads.get_mut(&bead) else {
                    return vec![];
                };
                b.assignee = run.clone();
                match run {
                    Some(r) => {
                        // Dispatch confirmed: move to Building and deliver the composed brief (worktree
                        // setup hook routed as the engineer's first action).
                        b.dispatched = true;
                        b.status = DomainStatusKind::Building;
                        Some((r, b.clone()))
                    }
                    None => {
                        b.dispatched = false;
                        None
                    }
                }
            };
            match info {
                Some((r, b)) => {
                    let goal_name = orch
                        .goals
                        .get(&b.goal)
                        .map(|g| g.name.clone())
                        .unwrap_or_else(|| b.goal.as_str().to_owned());
                    let config = config_for(orch, &b.project);
                    let brief = compose_brief(&b, &goal_name, &config);
                    vec![
                        send_prompt(&r, brief),
                        set_bead_status(&b.project, &bead, DomainStatusKind::Building),
                    ]
                }
                None => vec![],
            }
        }
        EventKind::BeadStatusSet { bead, status } => {
            if let Some(b) = orch.beads.get_mut(&bead) {
                // Entering Reviewing from a non-Reviewing status is a new review round — the same
                // rule the store applies to the authoritative `bead_review` column, folded over the
                // same ordered stream (a projection that agrees by construction).
                if matches!(status, DomainStatusKind::Reviewing)
                    && b.status != DomainStatusKind::Reviewing
                {
                    b.review_round += 1;
                }
                b.status = status;
            }
            if matches!(status, DomainStatusKind::Done) {
                // A completed bead unblocks dependents (wave) and may complete its goal (review gate).
                let mut cmds = vec![EngineCommand::EvaluateReady {
                    project: project.clone(),
                }];
                cmds.extend(maybe_complete_goal(orch, &bead));
                cmds
            } else {
                vec![]
            }
        }
        EventKind::ConditionEmitted { kind, on, .. } => {
            if let Some(p) = orch.projects.get_mut(&project) {
                if !p.open.iter().any(|(k, e)| *k == kind && *e == on) {
                    p.open.push((kind, on));
                }
            }
            vec![]
        }
        EventKind::ConditionResolved { trigger, on } => {
            if let Some(p) = orch.projects.get_mut(&project) {
                // Resolve every open kind whose descriptor's auto-resolve trigger matches the key.
                p.open
                    .retain(|(k, e)| !(*e == on && k.descriptor().auto_resolve_on == trigger));
            }
            vec![]
        }
        EventKind::GateWithheld { kind, on } => {
            // Mirror the durable `withheld_gate` table into the read-model projection (at most one
            // per entity — the store PK enforces it; here we replace any prior key on the entity).
            if let Some(p) = orch.projects.get_mut(&project) {
                p.withheld.retain(|(_, e)| *e != on);
                p.withheld.push((kind, on));
            }
            vec![]
        }
        EventKind::GateReleased { on, .. } => {
            if let Some(p) = orch.projects.get_mut(&project) {
                p.withheld.retain(|(_, e)| *e != on);
            }
            vec![]
        }
        // Agent-liveness/spawn/output events carry no orchestration read-model mutation (health is the
        // fleet fold's; the run→entity binding + the mechanical QUESTION mapping are the shell's).
        EventKind::DaemonReady { .. }
        | EventKind::AgentSpawned { .. }
        | EventKind::AgentOutput { .. }
        | EventKind::AgentRunStateChanged { .. }
        | EventKind::AgentAwaitingInput { .. }
        | EventKind::AgentRespawned { .. }
        | EventKind::AgentReaped { .. } => vec![],
    }
}

/// The data-driven on-entry action for a phase (ADR-005: read the descriptor, never branch on the
/// variant). Investigate/Review launch their ephemeral role; Dispatch asks the shell to evaluate
/// `ready`; the Plan gate pauses + raises `PLAN_REVIEW`; the Review entry raises `GOAL_REVIEW`; the
/// Deliver entry runs the delivery handler. All keyed by the descriptor's fields, not the variant.
fn on_enter_phase(
    orch: &mut OrchestrationState,
    goal: GoalId,
    phase: LifecyclePhase,
) -> Vec<EngineCommand> {
    let Some(g) = orch.goals.get(&goal) else {
        return vec![];
    };
    let project = g.project.clone();
    let involve = g.involve.clone();
    let action = PhaseAction::for_phase(phase);
    let config = config_for(orch, &project);
    let on = EntityRef::Goal(goal.clone());
    let mut cmds = vec![];
    if let Some(role) = action.launch_on_entry {
        // The Review-entry goal reviewer receives the routed goal-review instructions + judgment hook
        // as its kickoff (never `None` — a real reviewer would park at its prompt); other on-entry
        // ephemerals (the Investigate Scout) carry no kickoff.
        let kickoff = match role {
            AgentRole::Reviewer => Some(goal_review_brief(&config)),
            _ => None,
        };
        cmds.push(launch(
            config.harness,
            role,
            on.clone(),
            format!("{} for goal {}", role.label(), goal.as_str()),
            kickoff,
        ));
    }
    if action.dispatches_on_entry {
        cmds.push(EngineCommand::EvaluateReady {
            project: project.clone(),
        });
    }
    match action.condition {
        // Delivery is a rich handler (configured pipeline vs manual presentation + GOAL_COMPLETE).
        Some(ConditionKind::Delivery) => cmds.extend(deliver(orch, &goal)),
        // A per-goal involve-me gate (Plan → PLAN_REVIEW; Review → the blocking GoalReview gate).
        // Resolved via the one exhaustive `involve_for_moment` accessor; a per-goal override beats the
        // project default. (The deployed unconditional standing-condition emit is deleted — there is
        // no second emit mechanism.)
        Some(kind) => {
            if let Some(moment) = action.involve {
                if involve_for_moment(moment, &involve, &config).pauses() {
                    match moment {
                        // GOAL_REVIEW is a DURABLE blocking gate (condition + withheld gate),
                        // composed with the reviewer verdict — Deliver waits for the human approval.
                        InvolveMoment::GoalReview => {
                            cmds.extend(withhold(orch, &project, GateKind::GoalReview, &on));
                        }
                        // Plan's gate surfaces a PLAN_REVIEW condition only (its withhold is 3b's).
                        InvolveMoment::Plan | InvolveMoment::Delivery => {
                            if !orch.is_open(&project, kind, &on) {
                                cmds.push(emit_condition(&project, kind, on, None));
                            }
                        }
                    }
                }
            }
        }
        None => {}
    }
    cmds
}

// ── WorkerSignal ingestion (the keystone) — both tiers from one definition ────────────────────────────

/// Fold a worker's [`WorkerSignal`], keyed by the entity it inhabits. The tier (engineer↔captain vs
/// captain↔project) is **derived from the entity kind** — one definition, no per-tier branch. Every
/// variant has a defined effect (exhaustive, no catch-all).
pub fn worker(
    orch: &mut OrchestrationState,
    run: RunId,
    on: EntityRef,
    signal: WorkerSignal,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    match on.clone() {
        EntityRef::Bead(bead) => bead_signal(orch, run, bead, signal),
        // A captain is a supervised worker of its project orchestrator, folded by the SAME machinery.
        EntityRef::Goal(goal) => goal_signal(orch, run, goal, signal),
        // Workspace/Project-level workers (e.g. the project orchestrator) only surface conditions.
        EntityRef::Workspace(_) | EntityRef::Project(_) => other_signal(orch, on, signal),
    }
}

/// An engineer's signal on its bead (the `EngineerUnderCaptain` tier).
fn bead_signal(
    orch: &mut OrchestrationState,
    _run: RunId,
    bead: BeadId,
    signal: WorkerSignal,
) -> Vec<EngineCommand> {
    let Some(b) = orch.beads.get(&bead) else {
        return vec![];
    };
    let project = b.project.clone();
    let goal = b.goal.clone();
    let resolving = b.resolving_conflict;
    let config = config_for(orch, &project);
    match signal {
        // Active progress — recorded by liveness; no orchestration command.
        WorkerSignal::Working => vec![],
        // Done (or explicit review request): enter the always-on dev review.
        WorkerSignal::NeedsReview | WorkerSignal::Completed => {
            if resolving {
                // The conflict-resolver settled the merge → retry the ff-merge (it was a true conflict).
                if let Some(b) = orch.beads.get_mut(&bead) {
                    b.resolving_conflict = false;
                }
                vec![EngineCommand::Git(GitOp::FfMerge {
                    project,
                    goal,
                    bead,
                })]
            } else {
                enter_dev_review(orch, &project, &bead, &config)
            }
        }
        // A question the engineer cannot proceed without → QUESTION through the safety net.
        WorkerSignal::Question { text } => {
            let mut cmds = vec![set_bead_status(&project, &bead, DomainStatusKind::Question)];
            if !orch.is_open(
                &project,
                ConditionKind::Question,
                &EntityRef::Bead(bead.clone()),
            ) {
                cmds.extend(safety_net(
                    &project,
                    &EntityRef::Bead(bead.clone()),
                    SafetyTrigger::Question { text },
                ));
            }
            cmds
        }
        // Blocked → BLOCKED through the safety net (always surfaces, even under YOLO).
        WorkerSignal::Blocked { reason } => {
            if resolving {
                // The conflict-resolver could not settle the merge → escalate (unsettled).
                if let Some(b) = orch.beads.get_mut(&bead) {
                    b.resolving_conflict = false;
                }
                return safety_net(
                    &project,
                    &EntityRef::Bead(bead.clone()),
                    SafetyTrigger::ConflictUnsettled,
                );
            }
            let mut cmds = vec![set_bead_status(&project, &bead, DomainStatusKind::Blocked)];
            if !orch.is_open(
                &project,
                ConditionKind::Blocked,
                &EntityRef::Bead(bead.clone()),
            ) {
                cmds.extend(safety_net(
                    &project,
                    &EntityRef::Bead(bead.clone()),
                    SafetyTrigger::Blocked { reason },
                ));
            }
            cmds
        }
        // A discovery: out-of-scope → a new bead + escalate; a plan issue → re-plan.
        WorkerSignal::Found { kind, detail } => found(orch, &project, &goal, &bead, kind, detail),
    }
}

/// A captain's signal on its goal (the `CaptainUnderProject` tier) — the same review/escalation
/// machinery one level up.
fn goal_signal(
    orch: &mut OrchestrationState,
    run: RunId,
    goal: GoalId,
    signal: WorkerSignal,
) -> Vec<EngineCommand> {
    let Some(g) = orch.goals.get_mut(&goal) else {
        return vec![];
    };
    // Learn the captain's run from its signals (the recipient of the routed delivery pipeline).
    g.run = Some(run);
    let project = g.project.clone();
    let on = EntityRef::Goal(goal.clone());
    match signal {
        WorkerSignal::Working => vec![],
        // The goal reports done upward — the project orchestrator surfaces completion (FYI).
        WorkerSignal::NeedsReview | WorkerSignal::Completed => {
            if !orch.is_open(&project, ConditionKind::GoalComplete, &on) {
                vec![emit_condition(
                    &project,
                    ConditionKind::GoalComplete,
                    on,
                    None,
                )]
            } else {
                vec![]
            }
        }
        WorkerSignal::Question { text } => {
            if orch.is_open(&project, ConditionKind::Question, &on) {
                vec![]
            } else {
                safety_net(&project, &on, SafetyTrigger::Question { text })
            }
        }
        WorkerSignal::Blocked { reason } => {
            if orch.is_open(&project, ConditionKind::Blocked, &on) {
                vec![]
            } else {
                safety_net(&project, &on, SafetyTrigger::Blocked { reason })
            }
        }
        WorkerSignal::Found { detail, .. } => {
            // A goal-level plan issue invalidates the plan and re-enters Plan.
            let mut cmds = vec![emit_condition(
                &project,
                ConditionKind::PlanInvalidated,
                on.clone(),
                Some(detail),
            )];
            cmds.push(set_goal_phase(&project, &goal, LifecyclePhase::Plan));
            cmds
        }
    }
}

/// A workspace/project-level worker signal — surface a question/block/escalation; progress is a no-op.
fn other_signal(
    orch: &OrchestrationState,
    on: EntityRef,
    signal: WorkerSignal,
) -> Vec<EngineCommand> {
    let project = match &on {
        EntityRef::Project(p) => p.clone(),
        _ => return vec![],
    };
    match signal {
        WorkerSignal::Working | WorkerSignal::NeedsReview | WorkerSignal::Completed => vec![],
        WorkerSignal::Question { text }
            if !orch.is_open(&project, ConditionKind::Question, &on) =>
        {
            safety_net(&project, &on, SafetyTrigger::Question { text })
        }
        WorkerSignal::Blocked { reason }
            if !orch.is_open(&project, ConditionKind::Blocked, &on) =>
        {
            safety_net(&project, &on, SafetyTrigger::Blocked { reason })
        }
        WorkerSignal::Found { detail, .. } => {
            safety_net(&project, &on, SafetyTrigger::OutOfScope { detail })
        }
        _ => vec![],
    }
}

/// Out-of-scope → create a bead for the new work + escalate (the safety net); a plan issue →
/// PLAN_INVALIDATED + re-enter Plan (the board re-engages, 3b).
fn found(
    orch: &OrchestrationState,
    project: &ProjectId,
    goal: &GoalId,
    bead: &BeadId,
    kind: FoundKind,
    detail: String,
) -> Vec<EngineCommand> {
    match kind {
        FoundKind::OutOfScope => {
            let mut cmds = vec![create_bead(project, goal, detail.clone(), detail.clone())];
            cmds.extend(safety_net(
                project,
                &EntityRef::Bead(bead.clone()),
                SafetyTrigger::OutOfScope { detail },
            ));
            cmds
        }
        FoundKind::PlanIssue => {
            let on = EntityRef::Goal(goal.clone());
            let mut cmds = vec![];
            if !orch.is_open(project, ConditionKind::PlanInvalidated, &on) {
                cmds.push(emit_condition(
                    project,
                    ConditionKind::PlanInvalidated,
                    on,
                    Some(detail),
                ));
            }
            cmds.push(set_goal_phase(project, goal, LifecyclePhase::Plan));
            cmds
        }
    }
}

/// Enter the always-on dev review: move the bead to Reviewing (the store increments the authoritative
/// round) and launch an ephemeral reviewer whose **kickoff brief** carries the routed
/// `review_instructions` (delivered readiness-gated right after the spawn — without it a real
/// reviewer would park at its prompt forever). The review gate (`ask_before_reviewing`, default
/// auto) does not block the always-on dev review.
fn enter_dev_review(
    orch: &OrchestrationState,
    project: &ProjectId,
    bead: &BeadId,
    config: &OrchestrationConfig,
) -> Vec<EngineCommand> {
    let _ = orch;
    vec![
        set_bead_status(project, bead, DomainStatusKind::Reviewing),
        launch(
            config.harness,
            AgentRole::Reviewer,
            EntityRef::Bead(bead.clone()),
            format!("reviewer for bead {}", bead.as_str()),
            Some(review_brief(config)),
        ),
    ]
}

// ── Review verdict (orchestrator-judged) — both tiers ─────────────────────────────────────────────────

/// Fold a reviewer's verdict, with the **producing run** (the ephemeral reviewer it consumes). The
/// orchestrator (this fold) decides the mechanical outcome; the reviewer never gates the merge. A
/// bead verdict carries the round **bound at the reviewer's spawn**; a goal verdict uses the
/// engine-tracked goal round.
pub fn reviewed(
    orch: &mut OrchestrationState,
    run: RunId,
    on: EntityRef,
    verdict: ReviewVerdict,
    round: u32,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    match on {
        EntityRef::Bead(bead) => dev_reviewed(orch, run, bead, verdict, round),
        EntityRef::Goal(goal) => goal_reviewed(orch, goal, verdict, round),
        EntityRef::Workspace(_) | EntityRef::Project(_) => vec![],
    }
}

/// A dev-review verdict for a bead. A verdict whose spawn-bound round ≠ the current round is
/// **dropped** (stale — it can never merge the wrong round; the shell logs the drop). Approve →
/// (merge-gated) ff-merge; ChangesRequested → feedback + reset to Building, until the bound round
/// hits the cap → escalate exactly once. Either verdict **consumes** the ephemeral reviewer run
/// that produced it: it is reaped via the deployed Halt path (zero-problematic-state — no leaked
/// round-N reviewer lingering into round N+1, no spurious staleness from a parked idle pane).
fn dev_reviewed(
    orch: &mut OrchestrationState,
    run: RunId,
    bead: BeadId,
    verdict: ReviewVerdict,
    round: u32,
) -> Vec<EngineCommand> {
    let Some(b) = orch.beads.get(&bead) else {
        return vec![];
    };
    if round != b.review_round {
        // Stale: the round advanced past the one this reviewer was spawned to judge. Drop — emit
        // nothing (the edge logs it; the one-verdict-per-run guard already absorbed re-deliveries).
        return vec![];
    }
    let project = b.project.clone();
    let goal = b.goal.clone();
    let config = config_for(orch, &project);
    // The verdict consumes its reviewer: reap the ephemeral run through the existing Halt path.
    let reap_reviewer = EngineCommand::Domain(CommandKind::AgentControl(AgentCommand::Halt {
        run: run.clone(),
    }));
    match verdict {
        ReviewVerdict::Approved => {
            // The merge gate consults the posture: YOLO/auto ff-merges; Interactive/ask withholds the
            // ff-merge as a DURABLE `GateKind::Merge` gate until an explicit Approve releases it (the
            // record survives a restart — the deployed in-memory bool was lost on restart, stranding
            // the bead in Reviewing with a no-op Approve).
            if config.gate_pauses(config.gates.merge) {
                let mut cmds = vec![reap_reviewer];
                cmds.extend(withhold(
                    orch,
                    &project,
                    GateKind::Merge,
                    &EntityRef::Bead(bead.clone()),
                ));
                cmds
            } else {
                vec![
                    reap_reviewer,
                    EngineCommand::Git(GitOp::FfMerge {
                        project,
                        goal,
                        bead,
                    }),
                ]
            }
        }
        ReviewVerdict::ChangesRequested { feedback } => {
            let mut cmds = vec![reap_reviewer];
            if round >= config.max_review_rounds {
                // Bounded: rounds exhausted → escalate exactly once (the single transition guarantees it).
                cmds.extend(safety_net(
                    &project,
                    &EntityRef::Bead(bead.clone()),
                    SafetyTrigger::MaxRounds,
                ));
            } else {
                // Deliver the feedback down-channel and reset the worker so the loop CLOSES.
                if let Some(assignee) = orch.beads.get(&bead).and_then(|b| b.assignee.clone()) {
                    cmds.push(send_prompt(&assignee, feedback_brief(&feedback)));
                }
                cmds.push(set_bead_status(&project, &bead, DomainStatusKind::Building));
            }
            cmds
        }
    }
}

/// A goal-review verdict, **round-bound** at the goal-tier (the goal reviewer's spawn binds to the
/// authoritative `goal_review.round`). A verdict for a superseded round is dropped (stale), mirroring
/// `dev_reviewed`. Pass → **composed** with the human gate: if a `GoalReview` gate is still withheld
/// (the human is involved), record the verdict pass and wait for the human `Approve`; otherwise
/// (`never`) advance straight to Deliver. Fail → corrective beads + back to Dispatch, until the
/// authoritative round hits the cap → escalate.
fn goal_reviewed(
    orch: &mut OrchestrationState,
    goal: GoalId,
    verdict: ReviewVerdict,
    round: u32,
) -> Vec<EngineCommand> {
    let Some(g) = orch.goals.get(&goal) else {
        return vec![];
    };
    // Stale: the round advanced past the one this reviewer was spawned to judge — drop (the producer
    // already drops on the authoritative column; this is the read-model guard, like `dev_reviewed`).
    if round != g.goal_review_round {
        return vec![];
    }
    let project = g.project.clone();
    let on = EntityRef::Goal(goal.clone());
    let config = config_for(orch, &project);
    match verdict {
        ReviewVerdict::Approved => {
            if orch.withheld_gate(&project, &on).is_some() {
                // The human is involved (the GoalReview gate is still withheld) — record the verdict
                // half of the composed gate and wait for the human `Approve` (no double-advance).
                if let Some(g) = orch.goals.get_mut(&goal) {
                    g.goal_review_verdict_passed = true;
                }
                vec![]
            } else {
                // `never` (or the human already released) — advance on the reviewer's approved verdict
                // (delivery never precedes a goal-review pass).
                vec![set_goal_phase(&project, &goal, LifecyclePhase::Deliver)]
            }
        }
        ReviewVerdict::ChangesRequested { feedback } => {
            if round >= config.max_goal_rounds {
                safety_net(&project, &on, SafetyTrigger::MaxRounds)
            } else {
                // Corrective beads embed the routed feedback hook; re-dispatch, then re-review.
                vec![
                    create_bead(
                        &project,
                        &goal,
                        corrective_title(&feedback),
                        corrective_brief(&feedback, &config),
                    ),
                    set_goal_phase(&project, &goal, LifecyclePhase::Dispatch),
                ]
            }
        }
    }
}

// ── Dispatch (ready beads under the cap) + wave ───────────────────────────────────────────────────────

/// Dispatch the deployed `ready` set under **this project's** worker cap (read from its resolved
/// `OrchestrationConfig` via `config_for` — one home, never a fleet singleton, so two projects with
/// different caps are each honored): launch an engineer per slot (the shell binds the run + assigns
/// the bead, feeding `BeadAssigned` back to confirm + trigger the brief); beads beyond the cap
/// surface `CAPACITY` and stay queued.
pub fn ready(
    orch: &mut OrchestrationState,
    project: ProjectId,
    beads: Vec<BeadId>,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let config = config_for(orch, &project);
    let cap = config.max_workers as usize;
    // The dispatch gate (default Ask): under an Interactive posture a ready bead is **withheld** as a
    // `GateKind::Dispatch` gate before launching (the deployed Approve-dispatch requirement, wired).
    let dispatch_pauses = config.gate_pauses(config.gates.dispatch);
    // The project's active engineers: beads of THIS project that are dispatched/assigned OR holding a
    // withheld dispatch gate, and not yet done — the per-project count the cap is measured against
    // (a withheld gate holds its slot, so re-evaluation neither double-withholds nor over-launches).
    let active = orch
        .beads
        .iter()
        .filter(|(id, b)| {
            b.project == project
                && b.status != DomainStatusKind::Done
                && (b.dispatched
                    || b.assignee.is_some()
                    || orch
                        .withheld_gate(&project, &EntityRef::Bead((*id).clone()))
                        .is_some())
        })
        .count();
    let mut slots = cap.saturating_sub(active);
    let mut cmds = vec![];
    let mut over_cap = false;
    for bead in beads {
        let on = EntityRef::Bead(bead.clone());
        // Skip anything already dispatched/assigned or already gate-withheld (idempotent re-eval).
        let already = orch
            .beads
            .get(&bead)
            .is_some_and(|b| b.dispatched || b.assignee.is_some())
            || orch.withheld_gate(&project, &on).is_some();
        if already {
            continue;
        }
        if slots == 0 {
            over_cap = true;
            break;
        }
        if dispatch_pauses {
            // Withhold the dispatch (no user-facing condition; reflected in the bead's read-model
            // state) — an explicit `Approve{on=bead}` later releases it and launches the engineer.
            cmds.extend(withhold(orch, &project, GateKind::Dispatch, &on));
        } else {
            cmds.extend(dispatch_bead(orch, &project, &bead, &config));
        }
        slots -= 1;
    }
    if over_cap {
        // Capacity is informational (FYI) — the remaining ready beads stay queued for the next wave.
        cmds.push(emit_condition(
            &project,
            ConditionKind::Capacity,
            EntityRef::Project(project.clone()),
            None,
        ));
    }
    cmds
}

/// Provision + launch one engineer onto a bead: mark it dispatched (the in-flight guard), provision
/// its worktree/branch off the goal branch BEFORE the launch (the shell records the identity; the
/// launch reads it as cwd), then launch. Shared by the wave (`ready`) and the dispatch-gate release.
fn dispatch_bead(
    orch: &mut OrchestrationState,
    project: &ProjectId,
    bead: &BeadId,
    config: &OrchestrationConfig,
) -> Vec<EngineCommand> {
    let goal = match orch.beads.get_mut(bead) {
        Some(b) => {
            b.dispatched = true;
            b.goal.clone()
        }
        None => return vec![],
    };
    vec![
        EngineCommand::Git(GitOp::CreateBeadWorktree {
            project: project.clone(),
            goal,
            bead: bead.clone(),
        }),
        launch(
            config.harness,
            AgentRole::Engineer,
            EntityRef::Bead(bead.clone()),
            format!("engineer for bead {}", bead.as_str()),
            None, // the engineer's brief rides its BeadAssigned (the one dispatch channel)
        ),
    ]
}

// ── Git outcomes (conflict-resolver + rebase) ─────────────────────────────────────────────────────────

/// The fold-facing outcome of an approved bead's ff-merge: Merged → mark Done (wave + goal-gate follow);
/// a clean divergence → rebase; a true conflict → spawn the resolver agent.
pub fn merge_outcome(
    orch: &mut OrchestrationState,
    bead: BeadId,
    outcome: MergeAttempt,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let Some(b) = orch.beads.get(&bead) else {
        return vec![];
    };
    let project = b.project.clone();
    let goal = b.goal.clone();
    let config = config_for(orch, &project);
    match outcome {
        MergeAttempt::Merged => {
            if let Some(b) = orch.beads.get_mut(&bead) {
                b.merged = true;
            }
            // The store already recorded merged_sha; mark Done (its activity drives the wave + goal gate).
            vec![set_bead_status(&project, &bead, DomainStatusKind::Done)]
        }
        MergeAttempt::Diverged { conflict: false } => {
            // A clean divergence — the engine's decision is to rebase, then retry the ff-merge.
            vec![EngineCommand::Git(GitOp::Rebase {
                project,
                goal,
                bead,
            })]
        }
        MergeAttempt::Diverged { conflict: true } => {
            // A true conflict — spawn the conflict-resolver agent (never a silent human git handoff).
            if let Some(b) = orch.beads.get_mut(&bead) {
                b.resolving_conflict = true;
            }
            vec![launch(
                config.harness,
                AgentRole::ConflictResolver,
                EntityRef::Bead(bead.clone()),
                format!("conflict-resolver for bead {}", bead.as_str()),
                None,
            )]
        }
    }
}

/// The outcome of a rebase the shell performed: clean → retry the ff-merge; a conflict surfaced by the
/// rebase → spawn the resolver agent.
pub fn rebased(
    orch: &mut OrchestrationState,
    bead: BeadId,
    ok: bool,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let Some(b) = orch.beads.get(&bead) else {
        return vec![];
    };
    let project = b.project.clone();
    let goal = b.goal.clone();
    let config = config_for(orch, &project);
    if ok {
        vec![EngineCommand::Git(GitOp::FfMerge {
            project,
            goal,
            bead,
        })]
    } else {
        if let Some(b) = orch.beads.get_mut(&bead) {
            b.resolving_conflict = true;
        }
        vec![launch(
            config.harness,
            AgentRole::ConflictResolver,
            EntityRef::Bead(bead.clone()),
            format!("conflict-resolver for bead {}", bead.as_str()),
            None,
        )]
    }
}

// ── Safety-net entrypoints (Dead, budget) ─────────────────────────────────────────────────────────────

/// A Dead (respawn-exhausted) worker → escalate through the chokepoint; the worktree is **never**
/// auto-torn-down (the fold emits no Reap/teardown for a Dead agent).
pub fn agent_dead(
    orch: &OrchestrationState,
    _run: RunId,
    on: EntityRef,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let project = project_of(orch, &on);
    safety_net(&project, &on, SafetyTrigger::Dead)
}

/// A budget-cap crossing (3c) → escalate through the **same** chokepoint as every other escalation.
pub fn budget_exceeded(
    _orch: &OrchestrationState,
    project: ProjectId,
    on: EntityRef,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    safety_net(&project, &on, SafetyTrigger::Budget)
}

// ── Down-channel resume + gate approval (loop-closing) ────────────────────────────────────────────────

/// `ProvideAnswer`: deliver an answer/unblock to the worker, resolve its open QUESTION/BLOCKED, and
/// resume it to Building so the loop **closes** (the v1 unanswered/stuck antidote).
pub fn resume(
    orch: &mut OrchestrationState,
    run: RunId,
    on: EntityRef,
    text: String,
    _now_ms: u64,
) -> Vec<EngineCommand> {
    let project = project_of(orch, &on);
    let trigger = match status_of(orch, &on) {
        Some(DomainStatusKind::Blocked) => AutoResolveTrigger::BlockerCleared,
        _ => AutoResolveTrigger::AnswerProvided,
    };
    let mut cmds = vec![
        send_prompt(&run, text),
        resolve_condition(&project, trigger, on.clone()),
    ];
    if let EntityRef::Bead(bead) = &on {
        cmds.push(set_bead_status(&project, bead, DomainStatusKind::Building));
    }
    cmds
}

/// The **generic gate release**: an explicit human `Approve{on}` releases the one withheld gate on
/// the entity (at most one) AND resolves its paired condition via the descriptor's auto-resolve
/// trigger (the leak fix), then performs the kind's gated effect — Dispatch → launch the engineer;
/// Merge → ff-merge; Delivery → execute the pipeline; GoalReview → advance to Deliver iff the
/// reviewer verdict has already passed (the composed gate). No withheld gate → a no-op.
pub fn approve(orch: &mut OrchestrationState, on: EntityRef, _now_ms: u64) -> Vec<EngineCommand> {
    let project = project_of(orch, &on);
    let Some(kind) = orch.withheld_gate(&project, &on) else {
        return vec![];
    };
    // Release the gate + resolve its paired condition (computed before any further mutation).
    let mut cmds = release_gate_cmds(&project, kind, &on);
    match (kind, &on) {
        (GateKind::Dispatch, EntityRef::Bead(bead)) => {
            let config = config_for(orch, &project);
            cmds.extend(dispatch_bead(orch, &project, bead, &config));
        }
        (GateKind::Merge, EntityRef::Bead(bead)) => {
            if let Some(goal) = orch.beads.get(bead).map(|b| b.goal.clone()) {
                cmds.push(EngineCommand::Git(GitOp::FfMerge {
                    project: project.clone(),
                    goal,
                    bead: bead.clone(),
                }));
            }
        }
        (GateKind::Delivery, EntityRef::Goal(goal)) => {
            cmds.extend(execute_delivery(orch, goal));
        }
        (GateKind::GoalReview, EntityRef::Goal(goal)) => {
            // The human approved; advance only if the reviewer verdict has already passed (compose —
            // if the human approves first, the later passing verdict advances via `goal_reviewed`,
            // which now sees no withheld gate). No double-advance.
            if let Some(g) = orch.goals.get_mut(goal) {
                if g.goal_review_verdict_passed {
                    g.goal_review_verdict_passed = false;
                    cmds.push(set_goal_phase(&project, goal, LifecyclePhase::Deliver));
                }
            }
        }
        // A gate kind on an unexpected entity class (unrepresentable on the live path) — release only.
        _ => {}
    }
    cmds
}

// ── Goal completion + delivery ────────────────────────────────────────────────────────────────────────

/// When a bead reaches Done, check whether its goal is fully done; if so, run the goal-review gate
/// (opt-in) before delivery, or skip straight to Deliver. Emits only `SetGoalPhase`; the phase-entry
/// fold then performs that phase's data-driven action (Review → launch reviewer + GOAL_REVIEW; Deliver
/// → the delivery handler).
fn maybe_complete_goal(orch: &mut OrchestrationState, bead: &BeadId) -> Vec<EngineCommand> {
    let Some(b) = orch.beads.get(bead) else {
        return vec![];
    };
    let goal = b.goal.clone();
    let project = b.project.clone();
    let all_done = orch
        .beads
        .values()
        .filter(|x| x.goal == goal)
        .all(|x| x.status == DomainStatusKind::Done);
    if !all_done {
        return vec![];
    }
    let Some(g) = orch.goals.get(&goal) else {
        return vec![];
    };
    if g.delivered || matches!(g.phase, LifecyclePhase::Review | LifecyclePhase::Deliver) {
        return vec![]; // already gating/delivering — don't re-trigger
    }
    let config = config_for(orch, &project);
    // Goal review gates delivery: configured → Review; else (None = the typed skip) straight to
    // Deliver.
    let next = if config.goal_review.is_some() {
        LifecyclePhase::Review
    } else {
        LifecyclePhase::Deliver
    };
    vec![set_goal_phase(&project, &goal, next)]
}

/// The Deliver phase's on-entry handler (invoked from the generic phase-entry path when the descriptor's
/// condition is `Delivery`). A configured pipeline runs directly (routed to the captain, never parsed);
/// an empty setting presents the goal branch (DELIVERY). **Never merges to main** (no such command
/// exists). Auto-completes only when configured *and* delivery involvement is opted out; otherwise it
/// awaits a human go-ahead (`Approve`). A completed delivery emits GOAL_COMPLETE.
fn deliver(orch: &mut OrchestrationState, goal: &GoalId) -> Vec<EngineCommand> {
    let Some(g) = orch.goals.get(goal) else {
        return vec![];
    };
    let project = g.project.clone();
    let on = EntityRef::Goal(goal.clone());
    if g.delivered || orch.withheld_gate(&project, &on).is_some() {
        return vec![];
    }
    let delivery_override = g.involve.delivery.clone();
    let config = config_for(orch, &project);
    let auto = config.delivery.is_some()
        && !involve_gate(delivery_override.as_ref(), &config.involve_in_delivery).pauses();
    if auto {
        // Configured + opted out → execute now (route the pipeline to the captain) + complete.
        execute_delivery(orch, goal)
    } else {
        // Present for the user's go-ahead: withhold a DURABLE `GateKind::Delivery` gate (which surfaces
        // the paired DELIVERY condition; main untouched), then await `Approve` — the generic release
        // resolves the condition (the deployed open-DELIVERY leak fix).
        withhold(orch, &project, GateKind::Delivery, &on)
    }
}

/// Execute delivery: route the configured pipeline to the captain (verbatim — never parsed), then emit
/// GOAL_COMPLETE (FYI), distinct from the DELIVERY go-ahead. Sets the goal delivered (one completion).
fn execute_delivery(orch: &mut OrchestrationState, goal: &GoalId) -> Vec<EngineCommand> {
    let Some(g) = orch.goals.get(goal) else {
        return vec![];
    };
    if g.delivered {
        return vec![];
    }
    let project = g.project.clone();
    let run = g.run.clone();
    let config = config_for(orch, &project);
    let on = EntityRef::Goal(goal.clone());
    let mut cmds = vec![];
    if let Some(delivery) = &config.delivery {
        if let Some(run) = run {
            // Route the delivery pipeline to the captain to execute directly (never to main).
            cmds.push(send_prompt(&run, delivery_brief(delivery.text())));
        }
    }
    if !orch.is_open(&project, ConditionKind::GoalComplete, &on) {
        cmds.push(emit_condition(
            &project,
            ConditionKind::GoalComplete,
            on,
            None,
        ));
    }
    if let Some(g) = orch.goals.get_mut(goal) {
        g.delivered = true;
    }
    cmds
}

// ── Helpers ───────────────────────────────────────────────────────────────────────────────────────────

fn config_for(orch: &OrchestrationState, project: &ProjectId) -> OrchestrationConfig {
    orch.config(project)
}

/// Resolve an involve gate at a lifecycle moment: a present per-goal override beats the project
/// config default (the typed `InvolveChoice` maps onto the engine's `InvolveGate` — pure data, the
/// fold parses nothing).
/// The **one exhaustive involve-gate accessor** (no per-moment match arms scattered through the
/// fold): resolve the gate at a lifecycle moment, a per-goal override beating the project default.
fn involve_for_moment(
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

fn involve_gate(choice: Option<&InvolveChoice>, default: &InvolveGate) -> InvolveGate {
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

fn status_of(orch: &OrchestrationState, on: &EntityRef) -> Option<DomainStatusKind> {
    match on {
        EntityRef::Bead(b) => orch.beads.get(b).map(|x| x.status),
        _ => None,
    }
}

fn project_of(orch: &OrchestrationState, on: &EntityRef) -> ProjectId {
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
fn compose_brief(bead: &BeadOrch, goal: &str, config: &OrchestrationConfig) -> String {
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

/// The reviewer's brief — the routed `review_instructions` (`None` = the built-in reviewer persona).
fn review_brief(config: &OrchestrationConfig) -> String {
    match &config.dev_review {
        Some(instructions) => format!("## Review instructions\n{}", instructions.text()),
        None => {
            "Review the diff for correctness, tests, conventions, edge cases, and scope.".to_owned()
        }
    }
}

/// The goal reviewer's **kickoff** brief — the routed `goal_review` instructions (the goal-tier
/// analog of `review_brief`) plus the `goal_review_judgment` hook (how the orchestrator judges the
/// reviewer's output). Routed verbatim; never `None` (a real reviewer with no kickoff would park).
fn goal_review_brief(config: &OrchestrationConfig) -> String {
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

fn feedback_brief(feedback: &str) -> String {
    format!("## Review feedback — address each item, then re-signal for review\n{feedback}")
}

fn delivery_brief(pipeline: &str) -> String {
    format!("## Delivery — execute this pipeline directly (do NOT merge to main)\n{pipeline}")
}

fn corrective_title(feedback: &str) -> String {
    format!("Goal-review corrective work: {feedback}")
}

/// The corrective-bead brief on a ChangesRequested goal verdict — the reviewer's feedback plus the
/// routed `goal_review_feedback` hook (how engineers should address goal-review feedback). Verbatim.
fn corrective_brief(feedback: &str, config: &OrchestrationConfig) -> String {
    let mut out = format!("## Goal-review feedback — address each item\n{feedback}");
    if let Some(hook) = &config.goal_review_feedback {
        out.push_str("\n\n## How to address review feedback\n");
        out.push_str(hook.text());
    }
    out
}
