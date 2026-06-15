## MODIFIED Requirements

### Requirement: The complete field set, typed and sliced per consumer
The schema SHALL carry as **typed** fields: the autonomy **posture**; the **gate modes** (dispatch, merge);
the **dev and goal review-round limits**; the **plan / goal-review / delivery involve gates** (per-project
defaults; the per-goal override carrier lives on the goal model); the **worker cap**; the **harness**
(`agent_cmd`) + launch knobs (yolo/agent flags, template); the **budgets** (workspace monthly cap — root
tier only; per-project caps; alert threshold); the **on-completion pipeline**; the **board roster**. It
SHALL carry as **opaque NL-hook strings** (routed, never parsed): branching, worktree-setup, assignment
brief, dev/goal review instructions, bead-creation, tickets strategy, the judgment-criteria hooks,
involve-me. **Every** v1 knob SHALL map to a field, be owned by a named sibling change, or be recorded as
intentionally dropped. The loader SHALL produce **one resolved document sliced per consumer** —
`OrchestrationConfig` (only what the fold reads), `BudgetConfig` (cost, 3c), `LaunchConfig` (the supervisor
launch knobs), the roster (the board, 3b) — so the engine's config type never carries fields the fold
doesn't read.

There SHALL be **no `review` gate mode and no `ask_before_reviewing` field** in the schema or any resolved
slice: dev review is **always-on** (the deployed review loop runs unconditionally; the two binary
human-judgment gates are **dispatch** and **merge**), so a `review` gate mode is a parsed knob with no
behavioral consumer and is **deleted end-to-end** (direct cutover — no dead config).

Every **routed natural-language hook that is resolved SHALL have a live consumer**, or be deleted. The
loader's routed-hooks slice (the `hooks` slice resolved today as `bead_creation`, `dev_review_judgment`,
`tickets`) is currently resolved and dropped (no production reader); this change resolves that: **`branching`**
(goal-branch creation), **`bead_creation`** (decomposition — authoring bead acceptance criteria),
**`dev_review_judgment`** (the dev-review brief), and the launch-time hooks (worktree-setup, assignment
brief, involve-me, judgment-criteria) all reach consumers per `lifecycle-engine`. The **`tickets`** hook
SHALL be **deleted** — v1 has no ticketing consumer or capability, so it is recorded as **intentionally
dropped** (direct cutover — no dead config), to return only with a future ticketing capability. The
routed-hooks slice SHALL be **seeded to its consumers like the other slices** (not resolved-and-discarded).

#### Scenario: One loader, sliced consumers
- **WHEN** a `.orc/config` sets posture, gates, round limits, the harness, the worker cap, budgets, a
  roster, and NL hooks
- **THEN** one resolution produces the typed slices: the fold receives `OrchestrationConfig`, cost receives
  `BudgetConfig`, the launch seam receives `LaunchConfig`, the board its roster, and the routed hooks reach
  their lifecycle consumers — none carrying another's fields

#### Scenario: No vestigial knobs; every resolved hook has a consumer
- **WHEN** the schema and resolved slices are inspected
- **THEN** no `review` gate mode / `ask_before_reviewing` field and no `tickets` hook exist, and every
  remaining routed hook (`branching`, `bead_creation`, `dev_review_judgment`, plus the launch-time hooks)
  resolves to a value delivered to a live consumer — so no parsed field is resolved-and-dropped
