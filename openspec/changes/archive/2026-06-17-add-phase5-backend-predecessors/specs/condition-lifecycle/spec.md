## MODIFIED Requirements

### Requirement: Liveness-derived QUESTION conditions, emitted once

A `QUESTION` condition SHALL be emitted **at most once per await** for a Phase-1 `AwaitingInput` liveness
fact whose `AwaitingKind` is `Question` (or `Unknown`, which fails safe to a human): on the **entity the
run inhabits** (resolved via the run→entity binding), only on the transition **into** Awaiting when no open
`QUESTION` already exists on that entity. The inhabited entity MAY be a **bead, a goal, or a project** — in
particular a **bare fleet run** (launched directly, inhabiting the system project, with no goal/bead) whose
binding resolves to `EntityRef::Project` SHALL likewise surface a `QUESTION` on that project, so the
headline "no agent left with an unanswered question" invariant holds for **every** run, orchestrated or
not (the mapping carries no entity-kind guard). A `Permission`/`Menu` await answered by the Phase-1 write
path SHALL emit **no** condition. The condition SHALL auto-resolve when the agent resumes (transitions out
of Awaiting) — for a project-inhabited run as for a bead-inhabited one. `BLOCKED` is **not** a liveness
fact — it is emitted via the general emission API by Phase-3 orchestration from a domain/work signal, not
mapped here.

#### Scenario: Repeated awaiting facts yield exactly one open QUESTION that clears on resume

- **WHEN** the supervisor reports `AwaitingInput{Question}` repeatedly for one engineer run
- **THEN** exactly one open `QUESTION` condition exists on that bead (no duplicates)
- **AND** when the agent resumes work (transitions out of Awaiting), that condition auto-resolves

#### Scenario: A bare fleet run's question surfaces on its project and clears on resume

- **WHEN** a bare fleet run (inhabiting the system project, no goal/bead) reports `AwaitingInput{Question}`
- **THEN** exactly one open `QUESTION` condition exists on that project, routed to the Inbox (needs-you)
- **AND** when the run resumes (transitions out of Awaiting), that condition auto-resolves — while a
  `Permission`/`Menu` await on the same bare run emits no condition
