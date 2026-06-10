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

