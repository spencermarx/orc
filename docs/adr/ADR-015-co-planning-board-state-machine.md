# ADR-015: The co-planning Architecture Board state machine

- **Status:** Accepted — **realized in Phase 3b** (`add-rewrite-phase-3b-co-planning-board`)
- **Source of truth:** the [`co-planning-board` spec](../../openspec/specs/co-planning-board/spec.md)
- **Supplements:** [high-level plan §6 / §16](../../v2-specs/_planning/orc-rewrite-high-level-plan.md);
  builds on [ADR-003 (conditions/gates as data)](ADR-003-conditions-as-data.md),
  [ADR-005 (phases as data)](ADR-005-lifecycle-phases-as-data.md)

## Context
The co-planning **Architecture Board** is the novel, highest-risk piece of the orchestration brain — a
genuine **multi-agent deliberation** with no v1 prior art. The Plan phase launches a roster of
discipline agents who deliberate in their panes; the Captain synthesizes a plan the user can shape,
gated behind a durable approval. Two seams had no obvious shape and were resolved by a multi-persona
architecture-board deliberation (Lead Architect · Lead AI Eng · Lead Backend Eng · Fowler) before any
code; this ADR records the converged state machine.

## Decision — the typed seams

**Launch as data, not a branch.** The phase descriptor's `launch_on_entry` becomes
`LaunchSpec::{None | Role(AgentRole) | Roster}` (ADR-005); Plan carries `Roster` and emits a single
`EngineCommand::LaunchRoster{goal}` — no `if phase == Plan`. The **edge** expands the roster from
`ResolvedConfig.roster` (with a 3b-owned default-five fallback + four authored personas), admits
`min(roster, board_launch_budget)` under the **unified** worker cap (engineers **plus** live board
members), and feeds back `BoardLaunched{count}`. The Draft/Extend/Critique mode + the seed are
auto-detected at the edge from the goal's planning input and delivered in each member's kickoff.

**The present crosses on the Captain's existing signal — no new `DomainSignal` arm.** Members
deliberate in panes; the Captain (an agent) reads their output and writes `plan.json`. The edge
phase-gates the Captain's existing goal `WorkerSignal` (NeedsReview/Completed during Plan) into a
**new engine-internal** `EngineEvent::PlanSynthesized{goal, plan}` — parsing `plan.json` at the edge;
a malformed plan is a known typed state (an `Escalation` condition), never a fold panic or a hung Plan
phase. The fold **holds** the structured `Plan` on the goal and **owns** the `plan_version` counter
(mirroring the goal-review round), so a stale-version `Approve` is a pure-fold rejection.

**`plan.json` is THE versioned value; `plan.md` is `render(value)`** (no twin sync), written by the
write-only `EngineCommand::PlanArtifact` edge effect at `{project}/.orc/goals/<goal_id>/`. Feedback (a
fresh Captain synthesis or a direct `PlanEdited`) re-spins to a new version and does **not** release
the gate.

**The plan gate is a durable `GateKind::Plan` withhold** (M2's gates-as-data, restart-surviving) —
`paired_condition(Plan)=PlanReview`, so the **generic** `Approve{plan_version}` release resolves
`PLAN_REVIEW` with zero bespoke `PlanApproved` machinery. `Approve` carries the version it approves
(stale rejected); on release the fold hands the held plan to the edge `EngineCommand::DecomposePlan`,
which materializes the bead graph (real `description`/`acceptance_criteria` + `AddBeadDependency`,
resolving plan-local string keys to the **store-minted** `BeadId`s — the reason decomposition is an
edge expansion: the fold never sees the minted id) and advances to Dispatch.

**Cap accounting is a fold COUNT; identity lives at the edge.** `GoalOrch.board_members_live` is summed
into `ready()`'s unified active count. A member that dies mid-deliberation is **excluded, not
escalated**: the edge forks it from `AgentDead` into `BoardMemberEnded` (a pure cap decrement, emits
nothing) — `AgentDead`/the safety-net chokepoint stay role-blind. The present clears the count and
emits `EngineCommand::ReapBoard` (the edge halts the goal's live `BoardMember` panes by
`run_binding.role`).

**Restart reaps, it does not continue.** Board deliberation state is **not** persisted (continuity's
contract): a restart reaps the live board panes (a new `reconcile_live_run` arm) and, because the goal
is durably `phase=Plan`, re-enters the board loop. The plan **value** is rehydrated from `plan.json`
on disk **only** when a withheld `GateKind::Plan` survived — so a pre-restart `Approve{version}` still
decomposes without re-deliberating.

## Realization (the synthesizing Captain is provisioned — `close-homeless-backend-gaps`)
This state machine **assumed** a Captain inhabiting the goal to read the board and write `plan.json`,
but nothing launched one (the deployed e2e hand-launched it). The Captain is now **provisioned per
goal** by the fold (see [ADR-004](ADR-004-parametric-supervised-worker.md)). On board launch the edge
prompts that Captain to synthesize, carrying the routed **`bead_creation`** hook into its synthesis
brief — so the deployed requirement that decompose author each bead's `description`/`acceptance_criteria`
"from `plan.json` via the routed `bead_creation` hook, not the empty-acceptance fold helper" is now
**satisfiable on the live path**. The scout's investigation seeds the board's planning input alongside
the goal seed. Proven end-to-end by the golden-path integration test (no hand-launched Captain).

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
