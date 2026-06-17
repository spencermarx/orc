## ADDED Requirements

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
