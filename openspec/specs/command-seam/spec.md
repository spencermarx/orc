# command-seam Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-2-state-engine. Update Purpose after archive.
## Requirements
### Requirement: Entity-lifecycle commands and events
The protocol SHALL define the **entity-lifecycle commands** that create and mutate the write model
(e.g. `CreateProject`, `CreateGoal`, `CreateBead`, `SetGoalPhase`, `AddBeadDependency`, `AssignBead`,
`SetBeadStatus`, `EmitCondition`, `ResolveCondition`) and the corresponding **activity-log event** for
each, every variant exhaustively tagged with its companion `*Tag` + `tag()` arm + `ALL` array. (The
*policy* that decides when to issue these commands is Phase-3 orchestration; Phase 2 defines and persists
them.)

#### Scenario: Creating an entity is a command that writes a row and an event
- **WHEN** a `CreateGoal` command is applied
- **THEN** a `goal` row is written and a corresponding `GoalCreated` event is appended to the activity log
  in the same transaction
- **AND** with these commands defined, every write-model table can be populated and every projection has
  events to fold

### Requirement: Transactional command seam
Each command SHALL be applied inside a **single SQLite transaction** that (a) checks/writes the durable
idempotency-key row, (b) applies the write-model mutation, (c) appends the engine fold's emitted event to
the activity log assigning its per-topic sequence, and (d) updates any live-promise read-model row — then
commits. Subscribers SHALL be broadcast to **only after commit**. The in-memory topic log and idempotency
registry from the walking skeleton SHALL be **removed** (direct cutover) — the durable `activity_log` is
the source of sequence and history.

#### Scenario: A command commits state, event, and projection together
- **WHEN** a command is applied
- **THEN** the idempotency row, the write-model mutation, the activity-log event, and any live-promise
  projection update commit in one transaction, and only then is the delta broadcast
- **AND** a failure at any step rolls back all of them, and no in-memory log holds a sequence the durable store does not

### Requirement: Durable command idempotency
Command idempotency SHALL be a **committed** table keyed on the idempotency key, storing the original
`CommandOutcome`, so a re-delivered command — **including across a daemon restart** — is not applied a
second time and returns the original result. In Phase 2 the keys are retained in full (no TTL).

#### Scenario: A duplicate command after restart is not re-applied
- **WHEN** a command is applied, the daemon restarts, and the same idempotency key is re-delivered
- **THEN** it is recognized as a duplicate and the original outcome is returned, with no second effect

### Requirement: Run-to-entity binding is persisted at spawn
The launch/`AgentSpawned` path SHALL carry the `EntityRef` the run inhabits, and the write model SHALL
persist that binding (`Agent.inhabits`) **atomically when the run is spawned** — there is no separate bind
step and no window in which a run exists unbound. A run-scoped signal (e.g. a Phase-1 `AwaitingInput`
liveness fact carrying only a `RunId`) is thereby attributable to its bead/goal.

#### Scenario: A run is bound to its entity at spawn and resolvable later
- **WHEN** an engineer run is spawned to inhabit a bead
- **THEN** the run→bead binding is persisted in the same step as the spawn (the run is never unbound)
- **AND** a later run-scoped liveness fact resolves that `RunId` to the bead `EntityRef` via the binding

### Requirement: The command union is split by family
The wire command union SHALL be split by family — `CommandKind = Entity(EntityCommand) |
AgentControl(AgentCommand)` under one wire wrapper (each with companion `*Tag` + `ALL`) — so that routing a
command to the wrong seam is **unrepresentable**: `apply_domain` matches the family exhaustively
(entity-lifecycle → the transactional store seam; agent-control → the supervisor), and a misrouting is a
compile error, not a swallowed runtime rejection. (The deployed single-enum shape is what allowed the FATAL
silent drop.)

#### Scenario: Misrouting is a compile error
- **WHEN** a new agent-control command variant is added
- **THEN** the exhaustive family match forces it through the supervisor route; routing it to the store seam
  is not expressible

### Requirement: Fold-emitted agent-control commands ARE the client path
A fold-emitted `Launch{inhabits}` SHALL execute through **the same single launch function the client path
uses** (one function, two callers — no mirrored second implementation to drift): fold `AgentSpawned` into
fleet health (computing `over_cap` → `Capacity`), spawn via `host.launch`, persist the run→entity binding
(`apply_spawn(over_cap)`), and start `supervise_pane` — so a fold-launched run is stall/Dead-detected (the
zero-problematic-state invariant), never an unsupervised orphan. A fold-emitted `SendPrompt` SHALL resolve
the run's pane and deliver the text. (`AnswerPrompt`/`Halt` are client-only today.)

#### Scenario: A fold-dispatched bead launches a fully-supervised engineer via the one path
- **WHEN** the fold emits `AgentControl(Launch{inhabits=bead, …})` for a ready bead
- **THEN** the single launch path runs (health-fold + spawn + binding + supervision) — identical to a
  client-sent launch — and a fold-emitted `SendPrompt` is delivered to the run's pane

### Requirement: The human's commands have live producers
The human actions SHALL have wire producers into the fold: an **`Approve{on}`** command (releasing a
withheld gate — dispatch/merge/plan/goal-review/delivery) SHALL produce `EngineEvent::Approve`, and a
**`ProvideAnswer`/resume** command SHALL produce `EngineEvent::Resume` (delivering the answer to the run,
resolving the open QUESTION/BLOCKED, and resuming the worker). Without these, an Interactive-posture goal
parks at its gates with no wire path to release them — the "unanswered gate" failure this corpus exists to
kill, one layer up.

#### Scenario: An Interactive gate is releasable over the wire
- **WHEN** an approved bead awaits the merge gate under an Interactive project and the human sends `Approve{on}`
- **THEN** `EngineEvent::Approve` folds, the gate releases, and the merge proceeds
- **AND** a human answer to an open QUESTION produces `EngineEvent::Resume` — the answer is delivered and the worker resumes

### Requirement: The launch carrier is persona- and knob-typed
The launch carrier SHALL take a typed **`PersonaRef::Role(AgentRole) | Named(String)`** selector — the
default resolves by role (`{project}/.orc/{role}.md` > `personas/{role}.md`, additive, per the deployed
control-plane requirement); `Named` selects a specific persona (3b's per-member disciplines land purely
additively on this stable seam). The carrier SHALL also accept the **launch knobs** (yolo/agent flags,
template), seeded by config-resolution.

#### Scenario: Persona selection is typed at launch
- **WHEN** an engineer is launched (default selector) and later a board member is launched with `Named("security")`
- **THEN** the engineer gets its role-resolved persona and the board member its named discipline persona,
  through the same typed selector — no rework of the launch seam

### Requirement: CreateGoal carries the board's planning seed

The `CreateGoal` command SHALL carry a **`planning_seed: Option<String>`** — the board's planning input
(the user's direction or pasted plan), distinct from the goal `name` — and the seam SHALL write it to the
`goal.planning_seed` column and build the corresponding `GoalCreated` event carrying it, in the same
transaction as the goal row (the deployed transactional command-seam guarantee). A `None` seed is the
valid compose-from-scratch (Draft) state. The seed SHALL NOT be derived from, or overload, `name`.

#### Scenario: CreateGoal persists the seed alongside the name

- **WHEN** a `CreateGoal{name, planning_seed: Some(plan), …}` command is applied
- **THEN** the `goal` row records both `name` and `planning_seed`, the `GoalCreated` event carries both,
  and a later read resolves the goal's seed independently of its display name

