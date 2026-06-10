# dispatch Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-3a-orchestration-core. Update Purpose after archive.
## Requirements
### Requirement: Dispatch ready beads to engineers under the worker cap
Dispatch SHALL assign Phase-2 **`ready`** beads (deps done + unassigned) to engineers by emitting
`Launch{inhabits=bead}` + `AssignBead`, respecting the per-project **worker cap** (a dispatch beyond the
cap yields **Capacity**, not a failure), and applying the per-project **assignment-brief NL hook**
(routed to the agent, never parsed).

The assignment brief SHALL compose the bead's own fields (description + acceptance criteria + relevant
plan context, from Phase-2) with the routed NL hook.

#### Scenario: A ready bead is dispatched; over-cap throttles
- **WHEN** a bead becomes `ready` and the project is under its worker cap
- **THEN** an engineer is launched to inhabit that bead and the bead is assigned, with a brief composed
  from the bead's fields + the routed assignment hook
- **AND** when the cap is already reached, dispatch yields a `Capacity` signal and the bead stays queued

### Requirement: Wave dispatch re-evaluates ready on completion
When a bead is merged/`Done` and its dependents' dependencies are thereby all satisfied, the engine SHALL
**re-evaluate `ready`** and dispatch the newly-ready beads (subject to the cap) — so a multi-wave goal
progresses without external prompting.

#### Scenario: Completing a bead unblocks and dispatches the next wave
- **WHEN** bead A (which B depends on) becomes `Done`
- **THEN** B becomes `ready` and is dispatched (subject to the worker cap), with no external trigger

