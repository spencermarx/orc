## MODIFIED Requirements

### Requirement: Planning input modes — Draft, Extend, Critique — with the seed delivered

The board SHALL honor the goal's planning input (design spec §14): **Draft** (empty → compose from
scratch), **Extend** (a direction → build on it), **Critique** (a full pasted plan → critique rather than
author; renamed from "Review" so it does not collide with the lifecycle Review phase). The planning input
SHALL be the goal's **dedicated `planning_seed`** (carried on `CreateGoal`/`GoalCreated`, persisted on the
goal row) — **not** the goal's display `name`: the deployed `launch_roster` read of the goal name as the
seed is **deleted** (direct cutover), so a multi-paragraph pasted plan reaches the board intact and a short
name is never mistaken for a plan. The mode SHALL be **auto-detected at the edge** from the `planning_seed`
(an imperative-shell heuristic; `PlanMode` is not carried on the wire — the wire carries the input, the
edge derives the mode in one place), and the **seed delivered to each launched member** (via the launch
prompt/persona seed) so Extend/Critique receive their input rather than deliberating blind. Whether the
board pauses for the user (co-plan vs autonomous) SHALL remain governed by the deployed
`InvolveOverrides.plan` (`Always` = shape-with-me) — **no new co-plan toggle is added** (it would duplicate
that decision).

#### Scenario: Each mode changes behavior and the full seed reaches the members

- **WHEN** a goal is created with no `planning_seed` / a direction / a pasted plan (the name a short label
  in every case)
- **THEN** the board respectively drafts / extends / critiques, the auto-detected mode keys off the
  `planning_seed` (not the name), and the full direction or pasted plan is delivered to each launched member
  at launch — never the goal name in its place
