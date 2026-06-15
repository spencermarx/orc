# lifecycle-engine Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-3a-orchestration-core. Update Purpose after archive.
## Requirements
### Requirement: Orchestration is a pure fold
The orchestration engine SHALL be a pure fold `(state, event) → (state', commands)` with **zero I/O**. It
ingests `WorkerSignal`s, the Phase-2 entity/activity events, and liveness facts, and emits Phase-2
commands (`CreateGoal`/`CreateBead`/`SetGoalPhase`/`AssignBead`/`SetBeadStatus`/`EmitCondition`/
`ResolveCondition`/`Launch{inhabits}`/`SendPrompt`) plus git-topology effects. The imperative shell
(supervisor / git layer / command-seam / cost) SHALL execute the emitted commands; no policy code
performs I/O.

#### Scenario: A worker signal folds to emitted commands, not I/O
- **WHEN** a `WorkerSignal::Completed` is folded for a bead under review-approved policy
- **THEN** the fold returns the next state plus commands (e.g. ff-merge + `SetBeadStatus(Done)`), performing
  no I/O itself; the shell executes those commands

### Requirement: WorkerSignal ingestion
The engine SHALL ingest a worker's `WorkerSignal` and fold every variant to a defined effect: `Working` →
record progress (no command); `NeedsReview` → enter review (`SetBeadStatus(Reviewing{round})` + spawn the
reviewer); `Question{text}` → `EmitCondition(QUESTION, on=the run's inhabited entity, detail=text)`;
`Blocked{reason}` → `EmitCondition(BLOCKED, on=…, detail=reason)`; `Completed` → drive the review/merge
policy. A worker signal SHALL reach the fold via a typed ingestion event sourced from the supervisor's
structured observation (the exact carrier — a new `EventKind` vs the observation channel — is fixed in
this capability's t-spec, not deferred).

#### Scenario: Every WorkerSignal variant has a defined fold
- **WHEN** each of `Working` / `NeedsReview` / `Question` / `Blocked` / `Completed` is folded for a bead
- **THEN** the engine produces the variant's defined commands (progress note / review entry / QUESTION /
  BLOCKED / merge-policy respectively), with no variant unhandled (exhaustive, no catch-all)

### Requirement: Both supervision tiers from one parametric protocol
The orchestration fold SHALL instantiate the deployed parametric supervised-worker protocol at **both**
tiers — `EngineerUnderCaptain` **and** `CaptainUnderProject` — from the single definition, with no
per-tier branching. A captain is a supervised worker of its project orchestrator exactly as an engineer
is of its captain: it is launched (`Launch{inhabits=goal}`), and its `WorkerSignal`s fold through the same
review/dispatch/escalation machinery.

#### Scenario: A goal signals up to its project orchestrator like a bead to its captain
- **WHEN** a captain (goal) emits `NeedsReview` / `Completed` to its project orchestrator
- **THEN** the same judge → approve/feedback machinery runs at the `CaptainUnderProject` tier as at
  `EngineerUnderCaptain`, from the one parametric protocol (no tier-specific code path)

### Requirement: A configurable, data-driven phase lifecycle with per-phase action descriptors
A goal's lifecycle SHALL be a **configurable rail of phases as data**, and **each phase SHALL carry, as
data, the commands it emits and the policy condition it raises** — so the engine folds over the rail
**generically with no per-phase branching**. The canonical investigate→plan→decompose→dispatch→setup→
build→review→deliver rail is the **default composition** of the known phases, not a hard-coded ceiling; a
project MAY configure a rail that omits/reorders the known phases, and the engine SHALL drive it
identically. (Introducing a brand-new phase *kind* is a bounded domain addition; composing/omitting/
reordering the known phases is pure configuration data.)

#### Scenario: The default rail drives a goal generically from data
- **WHEN** a goal runs on the default rail
- **THEN** the engine advances it phase by phase, emitting each phase's commands + condition from the
  phase's data descriptor, with no per-phase branching in the engine

#### Scenario: A custom rail is driven with no engine change
- **WHEN** a project configures a rail that omits or reorders the known phases
- **THEN** the engine drives it correctly by folding its phase data — no code change, no per-phase hard-coding

#### Scenario: The Investigate phase launches scouts and the Setup phase injects the worktree hook
- **WHEN** a goal enters the Investigate phase, then later a bead enters Setup
- **THEN** Investigate launches Scout sub-sessions (`Launch{inhabits=goal}`, role `Scout`) per the phase
  descriptor, and Setup routes the `worktree.setup_instructions` NL hook to the engineer as its first
  action — both from phase data, not bespoke code

### Requirement: Out-of-scope and plan-issue discovery
The engine SHALL handle a worker's discovery signals: an **out-of-scope** discovery → `CreateBead` for the
new work (and escalate per the safety net); a **plan-issue** discovery (the plan is invalidated by new
information) → `EmitCondition(PLAN_INVALIDATED)` and re-enter the Plan phase (the board re-engages, 3b).
The discovery is carried by a typed `WorkerSignal` (e.g. a `Found{kind, detail}` variant — added with its
companion `*Tag`+`ALL`) rather than parsed from prose.

#### Scenario: Out-of-scope creates a bead; a plan issue re-plans
- **WHEN** an engineer reports an out-of-scope discovery
- **THEN** the engine emits `CreateBead` for it and escalates
- **AND** when an engineer reports a plan-issue, the engine emits `PLAN_INVALIDATED` and returns the goal to the Plan phase

### Requirement: A Captain agent is provisioned for every goal
The engine fold SHALL provision a **Captain agent** for every goal: the fold itself is the deterministic
**project/root orchestrator**, and the **Captain is the agent** that inhabits each goal and performs the
goal-level LLM work the fold delegates (notably synthesizing the board's plan). When a goal enters the
lifecycle (`GoalCreated`), the fold SHALL emit a launch for a **`Captain`** run inhabiting the goal — `AgentControl(Launch{inhabits=Goal})`, role `AgentRole::Captain`,
the deployed `captain` persona — executed by the one live launch path (the fold stays pure; the launch is
an emitted command). The Captain run SHALL bind through `run_binding.role`, count against the per-project
worker cap, and be reaped/relaunched by continuity's fleet rebuild like any run; its goal-tier
`WorkerSignal`s SHALL fold through the deployed `CaptainUnderProject` tier (the fold is the supervisor —
**no `ProjectOrc`/`RootOrc` agent** is provisioned). A goal with no live Captain (the deployed state today,
where the board has no one to synthesize and `execute_delivery` finds `g.run = None`) is the defect this
closes.

#### Scenario: A created goal provisions a Captain that synthesizes the plan
- **WHEN** a goal is created and enters the Plan phase
- **THEN** a `Captain` run already inhabits the goal (launched at goal entry, bound via `run_binding.role`,
  cap-counted), the board's deliberation is synthesized by that Captain, and delivery later drives the
  Captain run — with no test hand-launching a Captain

### Requirement: The goal's bound run is the Captain — disambiguated by role, never clobbered
The goal's authoritative bound run (`goal.run`, the one `execute_delivery` drives) SHALL be the **Captain**
run and SHALL be bound **by role**, never overwritten by another goal-inhabitant's signal. Multiple roles
inhabit `EntityRef::Goal` over a goal's life — the **Scout** (Investigate), the **board roster** (Plan),
the **goal Reviewer** (Review), and the **Captain** — all of which fold through `goal_signal`. The fold
SHALL set `goal.run` **only for the `Captain` role** (disambiguated via `run_binding.role`); a Scout's,
board-member's, or reviewer's `WorkerSignal` SHALL NOT rebind `goal.run`. (Today `goal_signal` binds
`goal.run = Some(run)` for any goal-entity signal, so once a Captain is provisioned a later Scout/reviewer
signal would clobber it and delivery would drive a dead run — this requirement closes that defect.)

#### Scenario: A scout signal does not steal the goal's bound run from the Captain
- **WHEN** a Captain inhabits a goal and a Scout (or board member, or reviewer) on the same goal emits a
  `WorkerSignal`
- **THEN** `goal.run` still resolves to the Captain run (the other inhabitant's signal folds without
  rebinding `goal.run`), and `execute_delivery` drives the Captain

### Requirement: A goal enters and runs the rail end-to-end in production
A goal created via the deployed `CreateGoal`/`GoalCreated` path SHALL enter the lifecycle at the
**rail-start phase** (Investigate) and be driven forward by the fold **without a pre-seeded downstream
`phase:`** — reusing the **deployed per-phase advances** (e.g. the board's Plan→Dispatch, decompose) plus
the **one missing arm this change adds**: the **Investigate phase SHALL advance to Plan** when its Scout(s)
complete, and the **scout findings SHALL seed the board's planning input** (the investigation becomes the
board's context). This change adds only the Investigate→Plan transition; it does not introduce a new
generic phase-successor mechanism (the other advances already exist). (Today the rail is exercised only
piecewise by tests that hardcode a downstream `phase:` and skip Investigate/Plan; the Investigate phase
launches a Scout but has no exit transition and no findings→Plan hand-off, so a real `CreateGoal` stalls
at Investigate.)

#### Scenario: A created goal flows Investigate→Plan with scout findings as context
- **WHEN** a goal enters Investigate and its Scout completes
- **THEN** the fold advances the goal to Plan, the scout's findings seed the board's planning input, and
  the rail continues to Decompose/Dispatch/…/Deliver — driven end to end by the fold in production

### Requirement: The resolved natural-language hooks are routed to their lifecycle consumers
Every resolved natural-language hook SHALL reach a **live consumer** at its lifecycle moment (verbatim,
unparsed — the engine never parses a hook); a hook with no consumer is dead config and SHALL be removed
(see `config-resolution`). This change wires the three currently-unconsumed routed hooks:

- **`branching`** SHALL be routed at **goal-branch creation** — threaded to the seam that **mints** the
  goal branch name (the branch name is decided store-side at goal/branch creation, not at `CreateGoalBranch`
  execution; routing therefore carries the hook to the naming seam, which entails the `CreateGoalBranch`
  command / branch-naming path carrying the hook field).
- **`bead_creation`** SHALL be routed at **decomposition**, authoring each `CreateBead`'s acceptance
  criteria from the hook — **replacing the deployed empty-acceptance fold helper** (which hardcodes an
  empty `acceptance_criteria`). This satisfies the deployed `co-planning-board` requirement that decompose
  emit beads "authored from `plan.json` via the routed `bead_creation` hook, not the deployed
  empty-acceptance fold helper," which is currently **unsatisfiable on the live path** (the hook is parsed
  and dropped). This is a G1-class fix (a deployed spec is unsatisfiable), not mere dead-config cleanup.
- **`dev_review_judgment`** SHALL be routed into the **dev-review reviewer's brief** at dev-review launch
  (the always-on dev review), supplying the human-authored pass/fail judgment criteria.

#### Scenario: Branching reaches the branch-naming seam
- **WHEN** a goal branch is created for a project whose config sets a `branching` hook
- **THEN** the hook string is delivered to the branch-naming seam (verbatim, unparsed) — not silently dropped

#### Scenario: Decomposition authors acceptance criteria from the bead-creation hook
- **WHEN** a plan is decomposed for a project whose config sets a `bead_creation` hook
- **THEN** each emitted `CreateBead` carries acceptance criteria authored via that hook — not the empty
  string the deployed fold helper produces

#### Scenario: The dev-review reviewer receives the judgment hook
- **WHEN** a dev review launches for a project whose config sets a `dev_review_judgment` hook
- **THEN** the reviewer's brief carries that hook verbatim as its pass/fail criteria

