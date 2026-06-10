# conflict-resolver Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-3a-orchestration-core. Update Purpose after archive.
## Requirements
### Requirement: Conflict resolution is a supervised agent, not a human git handoff
When a Phase-2 ff-merge reports a **conflict**, the engine SHALL spawn a **conflict-resolver agent**
(`Launch{inhabits}`) to resolve it. It SHALL emit `ESCALATION` **only if** the agent cannot settle the
conflict — never a silent hand-back to a human git operation.

#### Scenario: A conflict spawns a resolver; escalates only if unsettled
- **WHEN** an approved bead's ff-merge detects a conflict
- **THEN** a conflict-resolver agent is spawned to resolve it
- **AND** if it cannot settle the conflict, an `ESCALATION` condition is emitted (otherwise the merge proceeds)

### Requirement: Rebase-on-divergence is the engine's decision
The engine SHALL, on a **non-fast-forward divergence with no true conflict**, invoke the deployed
**rebase** primitive and then ff-merge; **only a true conflict** spawns the conflict-resolver agent. (The
deployed git-topology layer defers this rebase-then-merge decision to the engine.)

#### Scenario: Divergence rebases; conflict spawns the resolver
- **WHEN** an approved bead is not a fast-forward but has no true conflict
- **THEN** the engine invokes rebase then ff-merges (no resolver agent)
- **AND** when a true conflict exists, it spawns the conflict-resolver instead

