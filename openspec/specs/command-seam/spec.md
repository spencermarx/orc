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

