# delivery Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-3a-orchestration-core. Update Purpose after archive.
## Requirements
### Requirement: Configured pipeline vs manual branch-presentation; never merge to main unasked
When a goal completes, delivery SHALL follow the per-project setting: a **configured pipeline**
(`on_completion_instructions` present) is executed directly (routed to the agent, not parsed); an **empty**
setting yields the default **manual branch-presentation** (the goal branch is presented for inspection).
The system SHALL **never** merge the goal branch to main/default without an explicit request.

#### Scenario: Empty delivery presents the branch; configured runs the pipeline
- **WHEN** a goal completes with no `on_completion_instructions`
- **THEN** the goal branch is presented (a `DELIVERY` condition surfaces) and main is untouched
- **AND** when `on_completion_instructions` is set, that pipeline is executed directly, still without merging to main unasked

### Requirement: A delivered goal emits GOAL_COMPLETE
Once a goal is fully delivered, the engine SHALL `EmitCondition(GOAL_COMPLETE)` (FYI/ack, auto-resolves on
`Acknowledged`) — distinct from the `DELIVERY` go-ahead condition.

#### Scenario: Completion emits GOAL_COMPLETE
- **WHEN** a goal finishes delivery
- **THEN** a `GOAL_COMPLETE` (FYI) condition is emitted, separate from the earlier `DELIVERY` condition

