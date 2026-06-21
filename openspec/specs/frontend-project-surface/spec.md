# frontend-project-surface Specification

## Purpose
The §13 Project monitoring surface — one read-only OrchestratorSurface per project: the header (name /
autonomy posture / repo subline / cost-rollup pill / `+New-goal` affordance), the Active & Paused Goals bento
with each goal's state derived at its **native altitude** (`goalStatusFrom` over goal-owned fields, the embedded
feed over the folded War-Log, the per-goal footer from a bounded within-project fan-out), and the Goal-History
table (desktop only, §29.9). It is the sole composition root for the per-project monitoring view; the
cross-project Hub rollup is the Hub's **server-owned** concern (§28 / BF-8), never client-derived here.
## Requirements
### Requirement: The Project surface is composed at the route main from hooks + props-only view

The Project (§13) surface SHALL be composed at the route main (replacing the `ProjectMain` placeholder —
direct cutover, the placeholder is deleted not annotated) from `hooks/` view-models + props-only `view/`
organisms, with **no fifth `features/` layer** (the route main is the composition root). It SHALL render from
**one hook view-model** into **two presentational shells** (desktop / mobile, selected by the deployed
`useViewport` — the `Dock` `variant` pattern), and SHALL ship the **surface-owned data states** (loading /
empty / ready) plus the **connection-derived** degraded states (disconnected / reconnecting) as
acceptance-gating states at both viewports. **Protocol-level `error` is NOT a per-surface acceptance state**:
a `WireError` (`Unauthorized`/`UnknownTopic`/`BadRequest`) is a **global** connection signal (queries carry no
in-band error — `QueryResultKind` has no error arm), so the gateway surfaces it **once** at the connection
layer (an R9 toast via `useProtocolErrorToasts`), inherited by every surface, never duplicated per-surface or
silently swallowed (the N-1 fix; the precedent for Hub/Inbox/Bead/Goal surfaces — see ADR-026). The right-edge
dock SHALL be the deployed **OrchestratorSurface** (War-Log + Inbox + needs-you — non-conversational), reused
as-is.

#### Scenario: The Project route main composes the surface responsively

- **WHEN** the Project route renders at a desktop viewport and again at a mobile viewport
- **THEN** the same hook view-model feeds two presentational shells (desktop two-column bento + Goal-History
  table; mobile stacked cards, no history table per §29.9), the OrchestratorSurface dock is present, and the
  loading / empty / ready / disconnected / reconnecting states each render — with the `ProjectMain` placeholder
  gone

#### Scenario: A protocol error surfaces at the connection layer, not as a per-surface state

- **WHEN** the daemon emits a `ServerMessage::Error(WireError)` (e.g. `Unauthorized`)
- **THEN** the gateway folds it onto the projection (it is NOT swallowed) and the connection layer renders it
  once as an R9 toast — the Project surface stays in its data state (loading/empty/ready); no per-surface
  "error" acceptance state consumes the global protocol signal

### Requirement: The Active & Paused Goals bento renders goal state at its native altitude

The goals bento SHALL render a props-only **`GoalCard`** per active/paused goal — status dot + colored state
label + branch (mono) + a **`PhaseProgressUnderline`** (the 8-bar progress filled in the state color, a new
`view/` molecule distinct from the deployed `LifecycleRail`) + an embedded **`ActivityFeed`** (mono left-rail,
semantic glyphs) + a mono footer — with **blocked** (red edge), **paused** (recede), and **empty** ("No
active goals") variants. Its data sources SHALL be explicit (no decorative figure implying an unwired path):

- **The colored state** (Building / "Reviewing · R{n}" / Blocked / Paused / …) SHALL be a **specified, pure**
  `goalStatusFrom(goal, conditions)` over the goal-owned `GoalView` fields (`phase`, `review_round`,
  `withheld_gate`) + the goal's open conditions — NOT read from a non-existent goal-level `DomainStatus`
  (`DomainStatus` rides `BeadView.status`, not `GoalView`). A single goal's lifecycle state is authoritative on
  its own `GoalView` + conditions (the single-goal case — legitimately client-derived; this is **not** the
  §28 cross-project orchestrator-owned rollup). The mapping SHALL be table-tested; any colored-state value
  lacking a goal-owned wire source SHALL be **escalated as a BF**, never invented.
- **The embedded `ActivityFeed`** SHALL be sourced from the **folded `WarLogProjection`** filtered to the goal
  (and its beads) via the deployed `warLogRowLabel` — NOT from a raw `RecentActivity` query slice.
- **The footer** ("N beads · M live · $X · age") SHALL source each datum from a per-goal query: bead count ←
  `Beads{goal}`, live count ← `Roster{goal}`/`Fleet`, `$X` ← `Cost{Goal}`, age ← `created_at` — a
  within-project per-goal fan-out (bounded by the project's goal count), each an authoritative per-goal read.

It SHALL render each goal's/run's state at its **native altitude** and perform **no cross-project aggregation
and no client-derived "stalled" rollup** (the orchestrator-owned cross-project Stalled signal is the Hub's
server-owned concern per §28/BF-8) — a stalled run SHALL NOT light any project-level "stalled" figure here.
This §28 discipline SHALL be enforced **structurally** by the `no-runstate-rollup` lint gate (a `"Stalled"`
literal inside an aggregating call — `filter`/`reduce`/`some`/`every`/`count`/`map` — in `domain/`+`hooks/` is a
build error, so a rollup helper fails the gate the moment it is authored, not only if it reaches the bento) **in
addition to** the runtime test that a stalled run lights no project-level figure on the rendered surface.

#### Scenario: Goal cards derive state from goal-owned fields without inventing a stalled rollup

- **WHEN** the bento renders goals incl. a goal in Review round 2, a blocked goal, and a paused goal, with one
  goal's run stalled
- **THEN** `goalStatusFrom` maps them to "Reviewing · R2" / Blocked (red edge) / Paused (recede) from
  `phase`/`review_round`/`withheld_gate` + conditions, each card shows its phase-progress underline + the
  goal-filtered activity feed + the per-goal footer figures — and **no project-level "stalled" count is
  client-derived** from `RunState::Stalled` (no `domain/`/`hooks/` reduces run states into a count)

### Requirement: The Goal-History table renders completed goals from GoalHistory

The Goal-History panel SHALL render a **`GoalHistoryTable`** built on the change-(1) `Table` primitive, from
the deployed `GoalHistory{project}` query: columns Type · Goal · **Result** (`merged · PR#412` in success
tone / `abandoned` muted) · **Cost** · **When**. It SHALL render its empty state honestly, and (per §29.9) it
SHALL be **omitted on the mobile shell** (the mobile Project surface is the goals section only).

#### Scenario: The history table renders results and is desktop-only

- **WHEN** the Project surface renders at desktop with completed goals
- **THEN** the table shows each `GoalHistoryEntry` (merged·PR / abandoned, cost, when) via the `Table`
  primitive; at the mobile viewport the table is omitted (goals section only)

### Requirement: The cost-rollup pill reads Cost{Project} with honest availability

The header cost-rollup pill SHALL render the project spend via `useCost({Project})` (the deployed
`Cost{scope}` rollup) through `costFigureLabel`, honoring the §27 availability union — `Known`/`Estimated`/
`Unavailable` — and SHALL render **"cost unavailable" (muted) where telemetry is absent, never a fabricated
`$0`**. Cost SHALL be **server-rolled** (read from `Cost{Project}`), never client-summed in the view.

#### Scenario: A no-telemetry project shows "cost unavailable", not $0

- **WHEN** the project's `Cost{Project}` figure is `Unavailable`
- **THEN** the cost pill renders "cost unavailable" muted (not `$0`, not a green figure), and a `Known` figure
  renders the neutral mono rollup — both from the server-rolled `Cost` query, not a client sum

### Requirement: Derivation lives in domain + hooks; the new molecules are Storybook-first

The Project surface's derivation SHALL live in new `hooks/` view-models (`useProject`, `useGoals`,
`useGoalHistory`, `useCost`) over new pure `domain/` selectors — over `queryResults`: `projectViewFrom`,
`goalsFrom`, `goalHistoryFrom`, `goalStatusFrom`; and over the folded `WarLogProjection`: `goalActivityFrom`
— **never in `view/`** (the dep-cruiser boundary: `view/` is props-only, imports domain *types* only;
`domain/` is pure TS over wire enums with no React). Each new `view/`
molecule (`GoalCard`, `PhaseProgressUnderline`, `ActivityFeed`, `GoalHistoryTable`, `CostRollupPill`) SHALL be
built **Storybook-first** with its full state matrix proven by visual-regression + axe before it is wired.

#### Scenario: A new molecule is props-only and VR/axe-gated before wiring

- **WHEN** dep-cruiser + the Storybook VR/axe gates run
- **THEN** each new molecule imports no `gateway`/`hooks`/`@tanstack`/`zustand` and no domain *value*, renders
  its full state matrix from props in Storybook (a committed VR baseline + axe per state), and the derivation
  selectors/hooks are pure/thin in `domain/`+`hooks/` — not in the component

