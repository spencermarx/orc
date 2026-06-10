# condition-lifecycle Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-2-state-engine. Update Purpose after archive.
## Requirements
### Requirement: Condition emission and persistence
A condition SHALL be emitted onto an `EntityRef` and persisted with its kind, optional detail, an **open**
state, and its **resolution key** (its `AutoResolveTrigger` + its `on` entity). Routing (Inbox vs Ambient)
and the needs-you rollup SHALL derive **generically** from `ConditionKind::descriptor()` — no
per-condition branching.

#### Scenario: An emitted condition is persisted and routed by its descriptor
- **WHEN** a `Question` condition is emitted onto a bead
- **THEN** it is persisted open with its resolution key, routed to the Inbox, and counts toward "Needs
  you" — all derived from the descriptor

### Requirement: The resolution key binds emit to resolve
Each open condition SHALL carry a **resolution key** = `(AutoResolveTrigger, EntityRef)`. A resolve event
SHALL name that same key and resolve **exactly the open condition(s) matching it** — never a condition on
a different entity, never zero when one matches, never more than the matching set. The
`AutoResolveTrigger`s SHALL have corresponding appendable resolve events (so a trigger is representable on
the wire, not only as descriptor metadata).

#### Scenario: A trigger resolves only the matching open condition
- **WHEN** two `Question` conditions are open on two different beads (A and B), and an `AnswerProvided`
  resolve event keyed to bead A is appended
- **THEN** A's condition resolves and B's stays open

### Requirement: Auto-resolve clears the row idempotently
When a condition's bound resolve event (matched on its resolution key) is appended, the condition SHALL be
resolved: a `RESOLVED` log entry is written and the open row clears, **idempotent on the condition id** and
within one transaction. `RESOLVED` is a log entry, never a condition row or a filter.

#### Scenario: Re-delivering a trigger is a no-op
- **WHEN** the resolve event for an already-resolved condition is re-appended
- **THEN** nothing changes (the resolution is idempotent)

### Requirement: Read is not resolved
A read-but-unresolved needs-you condition SHALL still count toward the "Needs you" rollup until it actually
resolves.

#### Scenario: Reading does not clear a condition
- **WHEN** a needs-you condition is read but not yet resolved
- **THEN** it still counts toward "Needs you"

### Requirement: The Inbox queue projection
The Inbox SHALL be a live, auto-clearing queue projection of `Routing::Inbox` conditions; resolving a
condition SHALL clear its row synchronously (same transaction). Rendering is out of scope (Phase 4).

#### Scenario: The Inbox auto-clears on resolution
- **WHEN** an Inbox-routed condition resolves
- **THEN** it disappears from the Inbox queue projection in the same transaction, decrementing "Needs you"

### Requirement: Liveness-derived QUESTION conditions, emitted once
A `QUESTION` condition SHALL be emitted **at most once per await** for a Phase-1 `AwaitingInput` liveness
fact whose `AwaitingKind` is `Question` (or `Unknown`, which fails safe to a human): on the **entity the
run inhabits** (resolved via the run→entity binding), only on the transition **into** Awaiting when no open
`QUESTION` already exists on that entity. A `Permission`/`Menu` await answered by the Phase-1 write path
SHALL emit **no** condition. The condition SHALL auto-resolve when the agent resumes (transitions out of
Awaiting). `BLOCKED` is **not** a liveness fact — it is emitted via the general emission API by Phase-3
orchestration from a domain/work signal, not mapped here.

#### Scenario: Repeated awaiting facts yield exactly one open QUESTION that clears on resume
- **WHEN** the supervisor reports `AwaitingInput{Question}` repeatedly for one engineer run
- **THEN** exactly one open `QUESTION` condition exists on that bead (no duplicates)
- **AND** when the agent resumes work (transitions out of Awaiting), that condition auto-resolves

### Requirement: Capacity condition from the engine effect
The deployed `EngineCommand::Capacity` effect SHALL map mechanically to a `Capacity` condition (FYI,
ambient) — analogous to the liveness→QUESTION mapping — so a dispatch that hits the worker cap surfaces a
`Capacity` condition without Phase-3 policy.

#### Scenario: Hitting the worker cap emits a Capacity condition
- **WHEN** the engine emits an `EngineCommand::Capacity` effect (dispatch over the configured cap)
- **THEN** a `Capacity` condition is emitted (ambient/FYI), routed per its descriptor

