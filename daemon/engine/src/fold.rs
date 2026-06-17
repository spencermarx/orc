//! The engine **pure fold** `(state, event) → (state', commands)` with **zero I/O**.
//!
//! Phase 1 made this a fleet-**health** fold ([`FleetState`] + [`HealthPolicy`], ADR-006): the
//! supervisor feeds raw [`LivenessFact`]s (it never names a domain-health state) and the engine folds
//! them + per-project timeouts + an injected clock (`now_ms` data) into [`RunState`] transitions and
//! self-healing effects (Working/Idle → Stalled → respawn → Dead). **Phase 3a extends the same fold**
//! into the orchestration **brain**: [`EngineState`] now carries the [`OrchestrationState`] beside the
//! fleet, and the one [`fold`] ingests — over a single ordered event stream, no split-brain — worker
//! signals, the Phase-2 entity/activity events, review verdicts, git outcomes, and a budget fact, and
//! emits the deployed Phase-2 commands ([`EngineCommand::Domain`]) + git-topology ops
//! ([`EngineCommand::Git`]) the imperative shell executes. The engine stays pure; all effects run at
//! the edges.

use std::collections::BTreeMap;

use orc_protocol::domain::{
    AgentRole, BeadId, CommandKind, EntityRef, EventKind, GoalId, Harness, LivenessFact, Plan,
    ProjectId, RunId, RunState, WorkerSignal,
};

use crate::orchestration::{self, OrchestrationState};

/// The fleet **health timing** policy. Defaults from the design spec (§28/§21): stall 15m, restart
/// 30m, bounded respawns before escalation. Health timing **only** — the per-project worker cap
/// lives in each project's `OrchestrationConfig` (one home per fact; dispatch consults
/// `config_for(project)`, never a fleet singleton).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealthPolicy {
    /// No progress for this long ⇒ **Stalled**.
    pub stall_ms: u64,
    /// Stalled (no progress) for this long ⇒ **respawn** in the existing worktree.
    pub restart_ms: u64,
    /// How many respawns are attempted before the agent is escalated **Dead**.
    pub max_respawns: u32,
}

impl Default for HealthPolicy {
    fn default() -> Self {
        Self {
            stall_ms: 15 * 60_000,
            restart_ms: 30 * 60_000,
            max_respawns: 3,
        }
    }
}

/// One agent's folded health: its current liveness, the last time it made progress, and how many
/// respawns it has consumed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AgentHealth {
    run_state: RunState,
    last_progress_ms: u64,
    respawns: u32,
}

/// The folded fleet **health** state: each known run's health, plus the active [`HealthPolicy`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FleetState {
    agents: BTreeMap<RunId, AgentHealth>,
    policy: HealthPolicy,
}

impl FleetState {
    /// A fleet with a specific health policy (for tests under virtualized time).
    pub fn with_policy(policy: HealthPolicy) -> Self {
        Self {
            agents: BTreeMap::new(),
            policy,
        }
    }

    pub fn policy(&self) -> HealthPolicy {
        self.policy
    }

    /// A run's current liveness, if known.
    pub fn run_state(&self, run: &RunId) -> Option<RunState> {
        self.agents.get(run).map(|h| h.run_state)
    }

    /// How many respawns a run has consumed (for assertions/inspection).
    pub fn respawns(&self, run: &RunId) -> Option<u32> {
        self.agents.get(run).map(|h| h.respawns)
    }

    pub fn len(&self) -> usize {
        self.agents.len()
    }

    pub fn is_empty(&self) -> bool {
        self.agents.is_empty()
    }

    /// The number of agents that are not terminal (alive workers), for the capacity check.
    pub fn live_count(&self) -> usize {
        self.agents
            .values()
            .filter(|h| h.run_state != RunState::Dead)
            .count()
    }

    /// Rebuild fleet state from a reconcile sweep (e.g. the live tmux fleet on daemon boot). Each run
    /// is reported exactly once; an alive run starts at `last_progress = 0` (the boot instant).
    pub fn reconciled(runs: impl IntoIterator<Item = (RunId, RunState)>) -> Self {
        Self::reconciled_with_policy(runs, HealthPolicy::default())
    }

    /// As [`Self::reconciled`], but carrying a boot-resolved [`HealthPolicy`] (BF-5) — the production
    /// default unless the `ORC_HEALTH_*` env overrides set a faster one. Combines the reconcile sweep
    /// with the policy so the live fleet stalls/respawns on the configured timers from the boot instant.
    pub fn reconciled_with_policy(
        runs: impl IntoIterator<Item = (RunId, RunState)>,
        policy: HealthPolicy,
    ) -> Self {
        let mut fleet = FleetState::with_policy(policy);
        for (run, run_state) in runs {
            fleet.agents.insert(
                run,
                AgentHealth {
                    run_state,
                    last_progress_ms: 0,
                    respawns: 0,
                },
            );
        }
        fleet
    }
}

/// The full engine state: the fleet **health** fold beside the **orchestration** fold. One state, one
/// [`fold`], one ordered event stream — so liveness, worker signals, and entity events interleave
/// deterministically (no split-brain ordering between health and orchestration).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EngineState {
    pub fleet: FleetState,
    pub orch: OrchestrationState,
}

impl EngineState {
    /// An engine state with a specific health policy (for tests under virtualized time).
    pub fn with_policy(policy: HealthPolicy) -> Self {
        Self {
            fleet: FleetState::with_policy(policy),
            orch: OrchestrationState::default(),
        }
    }

    /// An engine state with a specific health policy + seeded orchestration state.
    pub fn new(fleet: FleetState, orch: OrchestrationState) -> Self {
        Self { fleet, orch }
    }

    // ── Health accessors (delegate to the fleet fold) ────────────────────────────────────────────
    pub fn run_state(&self, run: &RunId) -> Option<RunState> {
        self.fleet.run_state(run)
    }
    pub fn respawns(&self, run: &RunId) -> Option<u32> {
        self.fleet.respawns(run)
    }
    pub fn policy(&self) -> HealthPolicy {
        self.fleet.policy()
    }
    pub fn len(&self) -> usize {
        self.fleet.len()
    }
    pub fn is_empty(&self) -> bool {
        self.fleet.is_empty()
    }
}

/// A summarized git fast-forward-merge attempt — the **fold-facing** outcome of the shell's
/// `reconcilable_ff_merge` (the engine names beads, not branches; the shell resolves branch/worktree).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeAttempt {
    /// The goal branch fast-forwarded to the bead — or the bead was already contained. Done.
    Merged,
    /// Not a fast-forward (diverged). `conflict` distinguishes a true content conflict (→ resolver
    /// agent) from a clean divergence (→ rebase then ff-merge) — the engine's decision.
    Diverged { conflict: bool },
}

// `ReviewVerdict` now lives in `protocol` (serializable as the domain-signal marker payload — the
// shape frozen from the real-CLI spike recording — while staying off `EventKind`/the WS wire). The
// fold's judgment over it is unchanged; re-exported here so the engine vocabulary stays complete.
pub use orc_protocol::domain::ReviewVerdict;

/// A git-topology op the shell executes against real git (the engine names beads/goals; the shell
/// resolves branches + worktrees and runs the deployed serialized primitives). The provisioning ops
/// put branch/worktree creation on the **live** path: the shell records the resolved bead identity
/// on the bead row in the same transaction, and every later op reads that record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitOp {
    /// Provision the goal's branch off the project's `default_branch` (emitted at goal creation).
    /// Carries the routed **`branching`** NL hook (verbatim, unparsed — `None` = built-in naming):
    /// the fold routes the project's branch-naming guidance to the store-side naming seam, which
    /// records it as the goal branch's description (the hook's only consumer — a future naming agent
    /// reads it; today it is delivered, never dropped).
    CreateGoalBranch {
        project: ProjectId,
        goal: GoalId,
        branching: Option<String>,
    },
    /// Provision the bead's worktree + branch off the goal branch (emitted at dispatch, before the
    /// engineer's launch — the recorded identity becomes the launch cwd).
    CreateBeadWorktree {
        project: ProjectId,
        goal: GoalId,
        bead: BeadId,
    },
    /// Fast-forward-merge an approved bead's branch into its goal branch (`reconcilable_ff_merge`).
    FfMerge {
        project: ProjectId,
        goal: GoalId,
        bead: BeadId,
    },
    /// Rebase a diverged (but conflict-free) bead branch onto its goal branch, then the engine retries
    /// the ff-merge.
    Rebase {
        project: ProjectId,
        goal: GoalId,
        bead: BeadId,
    },
}

impl GitOp {
    /// The project the op executes under (the shell resolves its repo by the typed class
    /// discriminant — never executed for a system project). Exhaustive match (no catch-all).
    pub const fn project(&self) -> &ProjectId {
        match self {
            GitOp::CreateGoalBranch { project, .. }
            | GitOp::CreateBeadWorktree { project, .. }
            | GitOp::FfMerge { project, .. }
            | GitOp::Rebase { project, .. } => project,
        }
    }
}

/// A typed input to the fold. The only **health** inputs are [`Self::AgentSpawned`]/[`Self::Liveness`]/
/// [`Self::HaltRequested`] (no input carries a domain `RunState`). The **orchestration** inputs ingest
/// worker signals, Phase-2 activity events, review verdicts, git outcomes, the ready set, and a budget
/// fact — all stamped with `now_ms` data so the fold stays pure.
#[derive(Debug, Clone, PartialEq)] // not Eq: EventKind carries CostFigure (f64)
pub enum EngineEvent {
    /// An agent run was launched.
    AgentSpawned {
        run: RunId,
        role: AgentRole,
        harness: Harness,
    },
    /// A raw liveness fact from the supervisor, stamped with the observation time.
    Liveness {
        run: RunId,
        fact: LivenessFact,
        now_ms: u64,
    },
    /// A user `Halt` request (the user verb in the `Halt → Reap → AgentReaped` triple).
    HaltRequested { run: RunId },

    // ── Phase 3a: orchestration inputs ───────────────────────────────────────────────────────────
    /// A worker's [`WorkerSignal`] (the keystone ingestion), with the entity it inhabits **and the
    /// role** that inhabits it (both resolved by the shell from the run binding) — the carrier is its
    /// own first-class channel, never liveness. The role disambiguates the goal-inhabitants that all
    /// fold through `goal_signal` (Scout/board/reviewer/Captain): the goal's authoritative `run` binds
    /// **only** for the `Captain`, and the **Scout's** completion advances Investigate → Plan.
    Worker {
        run: RunId,
        role: AgentRole,
        on: EntityRef,
        signal: WorkerSignal,
        now_ms: u64,
    },
    /// A reviewer's structured verdict for a bead (dev review) or a goal (goal review), with the
    /// **producing run** (the reviewer; reaped when its verdict supersedes it). For a bead the
    /// `round` is the round **bound at the reviewer's spawn** (joined by the shell from the run
    /// binding — never the agent echoing a round, never recomputed); the fold **drops** a verdict
    /// whose bound round ≠ its read-model round (the projection of the authoritative `bead_review`
    /// column over the same ordered stream). For a goal the engine tracks the round itself (the
    /// deployed model has no goal-review column) and ignores the passed value. One event drives
    /// **both** review tiers (ADR-004).
    Reviewed {
        run: RunId,
        on: EntityRef,
        verdict: ReviewVerdict,
        round: u32,
        now_ms: u64,
    },
    /// A Phase-2 activity event fed back so the fold updates its orchestration read model (the CQRS-lite
    /// projection of the entity hierarchy + bead statuses + open conditions).
    Activity {
        project: ProjectId,
        event: EventKind,
        now_ms: u64,
    },
    /// The deployed `WorkTracking::ready` result (deps done + unassigned) for a project — the engine
    /// dispatches from this set under the cap (it never re-implements the ready query).
    Ready {
        project: ProjectId,
        beads: Vec<BeadId>,
        now_ms: u64,
    },
    /// The fold-facing outcome of a git ff-merge the shell performed for an approved bead.
    Merge {
        bead: BeadId,
        outcome: MergeAttempt,
        now_ms: u64,
    },
    /// The outcome of a rebase the shell performed for a diverged bead (`ok=false` ⇒ it conflicted).
    Rebased { bead: BeadId, ok: bool, now_ms: u64 },
    /// An agent went **Dead** (respawns exhausted, per the health fold), with the entity it inhabited —
    /// routed straight to the safety-net chokepoint (escalate; never auto-torn-down).
    AgentDead {
        run: RunId,
        on: EntityRef,
        now_ms: u64,
    },
    /// A budget-cap crossing from the cost bounded context (3c seam) — a domain event, **not** a
    /// liveness fact; it enters the **same** safety-net chokepoint as every other escalation (emitting
    /// `Escalation{cause:Budget}` on the scope, which the `ready()` circuit-breaker then consults).
    BudgetExceeded {
        project: ProjectId,
        on: EntityRef,
        now_ms: u64,
    },
    /// The **autonomous** budget un-pause (3c): cost re-evaluated spend against the (new-month/raised)
    /// cap and found it under, so it emits this fact — the engine resolves the scope's budget
    /// `Escalation` (via `EscalationHandled`), lifting the circuit-breaker. **Never** a human `Approve`
    /// (that path is for human-judgment gates).
    BudgetCleared {
        project: ProjectId,
        on: EntityRef,
        now_ms: u64,
    },
    /// The supervisor's `ProvideAnswer` down-channel: a human/parent answers an open `QUESTION` or
    /// clears a `BLOCKED` for a worker — the fold delivers it (`SendPrompt`), resolves the condition,
    /// and resumes the worker to `Building` so the loop **closes** (the v1 unanswered-leak antidote).
    Resume {
        run: RunId,
        on: EntityRef,
        text: String,
        now_ms: u64,
    },
    /// An explicit human approval releasing the one withheld gate on an entity (dispatch / merge /
    /// goal-review / delivery / plan — at most one per entity) under an Interactive posture: the fold
    /// releases the durable gate, resolves its paired condition, and performs the gated effect
    /// (launch / ff-merge / advance-to-Deliver / execute-delivery / decompose-the-plan). For a
    /// `GateKind::Plan` withhold the approval carries the `plan_version` it approves (a stale version
    /// is rejected by the fold); the four non-plan gates carry `None`.
    Approve {
        on: EntityRef,
        plan_version: Option<u32>,
        now_ms: u64,
    },

    // ── Phase 3b: the co-planning board ──────────────────────────────────────────────────────────
    /// The board's **Captain** synthesized a plan: the edge parsed `{project}/.orc/goals/<goal>/
    /// plan.json` on the Captain's Plan-phase completion `WorkerSignal` (no new `DomainSignal` arm)
    /// and produced this. The fold version-bumps + holds the plan, writes the artifact
    /// (`PlanArtifact`), reaps the deliberated board (`ReapBoard`), and runs the **present** (withhold
    /// `GateKind::Plan` if planning involvement pauses, else proceed to Decompose).
    PlanSynthesized {
        goal: GoalId,
        plan: Plan,
        now_ms: u64,
    },
    /// A direct user edit to the plan (a **named** edge producer re-read the on-disk plan; never a
    /// filesystem watcher of Orc's own writes). Re-spins to a new version and re-emits the artifact;
    /// does **not** release the withheld Plan gate.
    PlanEdited {
        goal: GoalId,
        plan: Plan,
        now_ms: u64,
    },
    /// The edge launched `count` board members onto the goal (the roster expansion result — the edge
    /// resolved the roster + the default-five fallback under the unified worker cap).
    BoardLaunched {
        goal: GoalId,
        count: usize,
        now_ms: u64,
    },
    /// A board member ended (Dead/reaped) mid-deliberation. The edge **forks** this from `AgentDead`
    /// for an ephemeral `BoardMember` so it is **excluded** (a pure cap decrement), never escalated —
    /// the Captain synthesizes from the survivors.
    BoardMemberEnded { goal: GoalId, now_ms: u64 },
}

/// A typed output of the fold — an effect for the imperative shell (supervisor/api/store/git) to
/// perform. Phase 3a adds [`Self::Domain`] (a deployed Phase-2 [`CommandKind`] applied via the command
/// seam), [`Self::Git`] (a git-topology op), and [`Self::EvaluateReady`] (run the deployed ready query
/// and feed back [`EngineEvent::Ready`]).
#[derive(Debug, Clone, PartialEq)] // not Eq: EventKind (via Publish) carries CostFigure (f64)
pub enum EngineCommand {
    /// Publish a wire event to subscribers.
    Publish(EventKind),
    /// Auto-respawn a stalled/crashed agent in its existing worktree (engine effect, never a user
    /// command).
    Respawn { run: RunId },
    /// Reap an agent — the terminal effect of a user `Halt`. The worktree is **preserved**.
    Reap { run: RunId },

    // ── Phase 3a: orchestration effects ──────────────────────────────────────────────────────────
    /// Apply a deployed Phase-2 command through the transactional command seam (`Db::apply_command`),
    /// which owns cycle-rejection, the authoritative review-round column, and condition idempotency.
    Domain(CommandKind),
    /// Run a git-topology op against real git (the deployed serialized ff-merge / rebase primitives).
    Git(GitOp),
    /// Ask the shell to run the deployed `WorkTracking::ready` query and feed back the result so the
    /// engine can dispatch newly-ready beads (it never re-implements the query).
    EvaluateReady { project: ProjectId },

    // ── Phase 3b: the co-planning board (write-only/edge-expansion effects; the fold names them) ───
    /// Write the plan artifacts at the goal's stable project-relative path: `plan.json` (the value)
    /// and `plan.md` (a deterministic `render(value)` — no twin sync). A **write-only** edge effect,
    /// a sibling of [`Self::Git`]; the fold performs no file I/O.
    PlanArtifact { goal: GoalId, plan: Plan },
    /// Expand the co-planning roster and launch the board members onto the goal. The edge resolves
    /// `ResolvedConfig.roster` (with the 3b default-five fallback), admits `min(roster, slots)` under
    /// the unified worker cap, launches each as a `BoardMember` (`PersonaRef::Named` + the mode seed),
    /// and feeds back [`EngineEvent::BoardLaunched`]. Roster-as-config never enters the fold.
    LaunchRoster { goal: GoalId },
    /// Reap the goal's live board members — the edge enumerates them by `run_binding.role` and halts
    /// each pane (orphan-free teardown at the present and on restart). Identity lives at the edge; the
    /// fold tracks only a count.
    ReapBoard { goal: GoalId },
    /// Materialize the approved plan's bead graph at the edge: create one bead per [`PlannedBead`]
    /// (carrying its **real** `description`/`acceptance_criteria`) and wire the dependency edges by
    /// resolving each plan-local `key` to the store-**minted** `BeadId`. Decomposition is an edge
    /// expansion (a sibling of [`Self::LaunchRoster`]) precisely because `CreateBead`'s id is minted
    /// store-side — the fold cannot wire `AddBeadDependency` by an id it never sees; it hands over the
    /// fold-held plan value (pure) and decides the phase advance to Dispatch separately.
    DecomposePlan { goal: GoalId, plan: Plan },
}

/// The pure fold. No I/O: it returns the next state and the effects to perform, nothing more. One
/// exhaustive match over [`EngineEvent`] routes health inputs to the fleet fold and orchestration
/// inputs to [`crate::orchestration`].
pub fn fold(state: &EngineState, event: EngineEvent) -> (EngineState, Vec<EngineCommand>) {
    let mut next = state.clone();
    let commands = match event {
        EngineEvent::AgentSpawned { run, role, harness } => {
            spawn(&mut next.fleet, run, role, harness)
        }
        EngineEvent::Liveness { run, fact, now_ms } => {
            health_fold(&mut next.fleet, &run, fact, now_ms)
        }
        EngineEvent::HaltRequested { run } => halt(&mut next.fleet, run),

        // Orchestration inputs fold over the orchestration state (pure; emits Phase-2 commands).
        EngineEvent::Worker {
            run,
            role,
            on,
            signal,
            now_ms,
        } => orchestration::worker(&mut next.orch, run, role, on, signal, now_ms),
        EngineEvent::Reviewed {
            run,
            on,
            verdict,
            round,
            now_ms,
        } => orchestration::reviewed(&mut next.orch, run, on, verdict, round, now_ms),
        EngineEvent::Activity {
            project,
            event,
            now_ms,
        } => orchestration::activity(&mut next.orch, project, event, now_ms),
        EngineEvent::Ready {
            project,
            beads,
            now_ms,
        } => orchestration::ready(&mut next.orch, project, beads, now_ms),
        EngineEvent::Merge {
            bead,
            outcome,
            now_ms,
        } => orchestration::merge_outcome(&mut next.orch, bead, outcome, now_ms),
        EngineEvent::Rebased { bead, ok, now_ms } => {
            orchestration::rebased(&mut next.orch, bead, ok, now_ms)
        }
        EngineEvent::AgentDead { run, on, now_ms } => {
            orchestration::agent_dead(&next.orch, run, on, now_ms)
        }
        EngineEvent::BudgetExceeded {
            project,
            on,
            now_ms,
        } => orchestration::budget_exceeded(&next.orch, project, on, now_ms),
        EngineEvent::BudgetCleared {
            project,
            on,
            now_ms,
        } => orchestration::budget_cleared(&next.orch, project, on, now_ms),
        EngineEvent::Resume {
            run,
            on,
            text,
            now_ms,
        } => orchestration::resume(&mut next.orch, run, on, text, now_ms),
        EngineEvent::Approve {
            on,
            plan_version,
            now_ms,
        } => orchestration::approve(&mut next.orch, on, plan_version, now_ms),
        EngineEvent::PlanSynthesized { goal, plan, now_ms } => {
            orchestration::plan_synthesized(&mut next.orch, goal, plan, now_ms)
        }
        EngineEvent::PlanEdited { goal, plan, now_ms } => {
            orchestration::plan_edited(&mut next.orch, goal, plan, now_ms)
        }
        EngineEvent::BoardLaunched {
            goal,
            count,
            now_ms,
        } => orchestration::board_launched(&mut next.orch, goal, count, now_ms),
        EngineEvent::BoardMemberEnded { goal, now_ms } => {
            orchestration::board_member_ended(&mut next.orch, goal, now_ms)
        }
    };
    (next, commands)
}

// ── Fleet-health sub-fold (Phase-1 behavior, unchanged) ──────────────────────────────────────────────

/// Track a freshly-spawned run. The worker cap is enforced where dispatch decides (the
/// orchestration fold's `ready`, per project) — a spawn carries no fleet-singleton capacity check.
fn spawn(
    fleet: &mut FleetState,
    run: RunId,
    role: AgentRole,
    harness: Harness,
) -> Vec<EngineCommand> {
    fleet.agents.insert(
        run.clone(),
        AgentHealth {
            run_state: RunState::Working,
            last_progress_ms: 0,
            respawns: 0,
        },
    );
    vec![EngineCommand::Publish(EventKind::AgentSpawned {
        run: run.clone(),
        role,
        harness,
    })]
}

/// Reap a run on a user `Halt` (the worktree is preserved by the shell).
fn halt(fleet: &mut FleetState, run: RunId) -> Vec<EngineCommand> {
    if let Some(h) = fleet.agents.get_mut(&run) {
        h.run_state = RunState::Dead;
    }
    vec![
        EngineCommand::Reap { run: run.clone() },
        EngineCommand::Publish(EventKind::AgentReaped { run }),
    ]
}

/// Fold one liveness fact through the health policy for a single run.
fn health_fold(
    fleet: &mut FleetState,
    run: &RunId,
    fact: LivenessFact,
    now_ms: u64,
) -> Vec<EngineCommand> {
    let policy = fleet.policy;
    let Some(h) = fleet.agents.get_mut(run) else {
        return vec![]; // a fact for an unknown run — nothing to fold
    };
    if h.run_state == RunState::Dead {
        return vec![]; // terminal: a Dead agent is never resurrected by a stray fact
    }
    match fact {
        LivenessFact::OutputDelta => {
            h.last_progress_ms = now_ms;
            transition(h, RunState::Working, run)
        }
        LivenessFact::TurnDone => {
            h.last_progress_ms = now_ms;
            transition(h, RunState::Idle, run)
        }
        LivenessFact::AwaitingInput { detail } => {
            h.last_progress_ms = now_ms;
            // The health transition keys off the narrow `detail.kind()` (Awaiting regardless of
            // which kind), but the published event forwards the **full** `detail` so a `Menu`
            // await's options reach the wire — collapsing to `kind` here would strand them.
            let _ = detail.kind();
            let mut cmds = transition(h, RunState::Awaiting, run);
            cmds.push(EngineCommand::Publish(EventKind::AgentAwaitingInput {
                run: run.clone(),
                detail,
            }));
            cmds
        }
        LivenessFact::PaneDead { status: _ } => fail(h, run, now_ms, policy),
        LivenessFact::Heartbeat => {
            let elapsed = now_ms.saturating_sub(h.last_progress_ms);
            match h.run_state {
                RunState::Working | RunState::Idle if elapsed > policy.stall_ms => {
                    transition(h, RunState::Stalled, run)
                }
                RunState::Stalled if elapsed > policy.restart_ms => fail(h, run, now_ms, policy),
                _ => vec![],
            }
        }
    }
}

/// Move an agent to a new liveness state, publishing the change only on an actual transition.
fn transition(h: &mut AgentHealth, new: RunState, run: &RunId) -> Vec<EngineCommand> {
    if h.run_state == new {
        return vec![];
    }
    h.run_state = new;
    vec![EngineCommand::Publish(EventKind::AgentRunStateChanged {
        run: run.clone(),
        run_state: new,
    })]
}

/// A failure (stall past the restart timeout, or a crash): respawn in the worktree while attempts
/// remain, else escalate **Dead** (never auto-torn-down — the worktree may hold uncommitted work).
fn fail(h: &mut AgentHealth, run: &RunId, now_ms: u64, policy: HealthPolicy) -> Vec<EngineCommand> {
    if h.respawns < policy.max_respawns {
        h.respawns += 1;
        h.run_state = RunState::Working;
        h.last_progress_ms = now_ms;
        vec![
            EngineCommand::Respawn { run: run.clone() },
            EngineCommand::Publish(EventKind::AgentRespawned { run: run.clone() }),
        ]
    } else {
        h.run_state = RunState::Dead;
        vec![EngineCommand::Publish(EventKind::AgentRunStateChanged {
            run: run.clone(),
            run_state: RunState::Dead,
        })]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orc_protocol::domain::AwaitingDetail;

    fn spawn_ev(run: &str) -> EngineEvent {
        EngineEvent::AgentSpawned {
            run: RunId::new(run),
            role: AgentRole::Engineer,
            harness: Harness::Fake,
        }
    }

    fn live(run: &str, fact: LivenessFact, now_ms: u64) -> EngineEvent {
        EngineEvent::Liveness {
            run: RunId::new(run),
            fact,
            now_ms,
        }
    }

    fn fast_policy() -> HealthPolicy {
        HealthPolicy {
            stall_ms: 100,
            restart_ms: 200,
            max_respawns: 2,
        }
    }

    #[test]
    fn output_delta_keeps_working_and_emits_only_on_change() {
        let s0 = EngineState::default();
        let (s1, c1) = fold(&s0, spawn_ev("a"));
        assert_eq!(s1.run_state(&RunId::new("a")), Some(RunState::Working));
        assert_eq!(c1.len(), 1); // AgentSpawned

        let (s2, c2) = fold(&s1, live("a", LivenessFact::OutputDelta, 10));
        assert!(c2.is_empty());
        assert_eq!(s2.run_state(&RunId::new("a")), Some(RunState::Working));

        let (s3, c3) = fold(&s2, live("a", LivenessFact::TurnDone, 20));
        assert_eq!(s3.run_state(&RunId::new("a")), Some(RunState::Idle));
        assert_eq!(c3.len(), 1);
    }

    #[test]
    fn awaiting_input_is_surfaced_and_not_a_stall() {
        let (s1, _) = fold(&EngineState::with_policy(fast_policy()), spawn_ev("a"));
        let (s2, cmds) = fold(
            &s1,
            live(
                "a",
                LivenessFact::AwaitingInput {
                    detail: AwaitingDetail::Question,
                },
                10,
            ),
        );
        assert_eq!(s2.run_state(&RunId::new("a")), Some(RunState::Awaiting));
        assert!(cmds.iter().any(|c| matches!(
            c,
            EngineCommand::Publish(EventKind::AgentAwaitingInput { .. })
        )));
        let (s3, c3) = fold(&s2, live("a", LivenessFact::Heartbeat, 100_000));
        assert_eq!(s3.run_state(&RunId::new("a")), Some(RunState::Awaiting));
        assert!(c3.is_empty());
    }

    #[test]
    fn stall_then_respawn_then_dead_under_virtual_time() {
        let policy = fast_policy();
        let s = EngineState::with_policy(policy);
        let (mut s, _) = fold(&s, spawn_ev("a"));
        let run = RunId::new("a");
        let (next, _) = fold(&s, live("a", LivenessFact::OutputDelta, 0));
        s = next;

        let (next, c) = fold(&s, live("a", LivenessFact::Heartbeat, 1000));
        s = next;
        assert_eq!(s.run_state(&run), Some(RunState::Stalled));
        assert!(matches!(
            c.as_slice(),
            [EngineCommand::Publish(EventKind::AgentRunStateChanged {
                run_state: RunState::Stalled,
                ..
            })]
        ));

        let (next, c) = fold(&s, live("a", LivenessFact::Heartbeat, 2000));
        s = next;
        assert_eq!(s.run_state(&run), Some(RunState::Working));
        assert_eq!(s.respawns(&run), Some(1));
        assert!(c.iter().any(|x| matches!(x, EngineCommand::Respawn { .. })));

        let (next, _) = fold(&s, live("a", LivenessFact::Heartbeat, 3000));
        s = next;
        let (next, _) = fold(&s, live("a", LivenessFact::Heartbeat, 4000));
        s = next;
        assert_eq!(s.respawns(&run), Some(2));
        assert_eq!(s.run_state(&run), Some(RunState::Working));

        let (next, _) = fold(&s, live("a", LivenessFact::Heartbeat, 5000));
        s = next; // Stalled
        let (next, c) = fold(&s, live("a", LivenessFact::Heartbeat, 6000));
        s = next;
        assert_eq!(s.run_state(&run), Some(RunState::Dead));
        assert!(c.iter().any(|x| matches!(
            x,
            EngineCommand::Publish(EventKind::AgentRunStateChanged {
                run_state: RunState::Dead,
                ..
            })
        )));
    }

    #[test]
    fn a_crash_respawns_then_dies_when_exhausted() {
        let policy = HealthPolicy {
            max_respawns: 1,
            ..fast_policy()
        };
        let (s, _) = fold(&EngineState::with_policy(policy), spawn_ev("a"));
        let run = RunId::new("a");
        let (s, c) = fold(&s, live("a", LivenessFact::PaneDead { status: 1 }, 10));
        assert_eq!(s.run_state(&run), Some(RunState::Working));
        assert!(c.iter().any(|x| matches!(x, EngineCommand::Respawn { .. })));
        let (s, _) = fold(&s, live("a", LivenessFact::PaneDead { status: 1 }, 20));
        assert_eq!(s.run_state(&run), Some(RunState::Dead));
    }

    #[test]
    fn halt_reaps_via_the_vocabulary_triple() {
        let (s, _) = fold(&EngineState::default(), spawn_ev("a"));
        let (s, c) = fold(
            &s,
            EngineEvent::HaltRequested {
                run: RunId::new("a"),
            },
        );
        assert_eq!(s.run_state(&RunId::new("a")), Some(RunState::Dead));
        assert!(c.iter().any(|x| matches!(x, EngineCommand::Reap { .. })));
        assert!(c
            .iter()
            .any(|x| matches!(x, EngineCommand::Publish(EventKind::AgentReaped { .. }))));
    }
}
