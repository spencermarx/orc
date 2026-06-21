# Add the Project (§13) monitoring surface + the War-Log cold-seed

## Why

Phase-5 change (2). The board (2026-06-20) **split** the originally-planned `add-monitoring-surfaces`
(Hub §11 + Project §13) because the two halves have different data-source status:

- **Project §13 is per-project and fully served by the deployed wire** (`Goals`/`GoalHistory`/`Cost`/`Inbox`/
  `RecentActivity` + the per-project `Fleet` roster) — **zero wire gap**. It ships now.
- **Hub §11 is a cross-project rollup with a backend gap (BF-8):** §28 ("**Stalled is orchestrator-owned,
  never a UI heuristic**") forbids the client deriving the Hub metrics by fanning out N per-project
  subscriptions and summing `RunState::Stalled` (run-health Stalled ≠ the orchestrator project-stall signal),
  and Shipped/Spend/footers carry windowed/comparative figures the flat queries can't express. The Hub read
  model is **server-owned** → it waits on a `WorkspaceRollup` backend predecessor (`add-workspace-rollup`,
  BF-8) then `add-hub-surface`. (Exactly the BF-7→Settings precedent.)

So **this change is Project §13 only**, plus the **BF-3 War-Log cold-seed gateway wiring** (the
OrchestratorSurface dock is on the Project surface, so it needs the seed). The faked-Hub alternative (client
fan-out re-deriving an orchestrator-owned read model) is rejected per the "do not fake — escalate a wire
addition" mandate.

## What Changes

A new capability **`frontend-project-surface`** (the §13 route main, replacing the `ProjectMain` placeholder
— direct cutover) + a **MODIFY to `frontend-gateway`** (the BF-3 cold-seed). Composes the deployed Phase-4
library + the change-(1) control primitives (`Table`, `Meter`); the OrchestratorSurface dock is reused as-is.

- **The Project surface (§13 + §29.9 mobile):** the header (project name + mono subline + autonomy posture +
  cost-rollup pill + the `+New-goal` affordance); the **Active & Paused Goals bento** (a new props-only
  `GoalCard` molecule: status dot + branch + colored state + a new **phase-progress-underline** molecule +
  an embedded `ActivityFeed` molecule + a mono footer; **blocked** = red edge, **paused** = recede, empty
  variant); the **Goal-History** table (on the change-(1) `Table`: Type · Goal · Result `merged·PR#`/
  `abandoned` · Cost · When); the **cost-rollup pill** (on `Meter`/`costFigureLabel`, the §27 availability
  union — never `$0`). Both LayoutShells from **one hook view-model**; mobile omits the history table (§29.9).
  Every surface ships empty/loading/error/reconnect/degraded as **acceptance-gating** states.
- **New `hooks/` view-models:** `useProject(id)`, `useGoals(project)`, `useGoalHistory(project)`,
  `useCost(scope)` (serves the Project cost pill `Cost{Project}` now + Goal/Hub later). New `domain/`
  selectors: `projectViewFrom`, `goalsFrom`, `goalHistoryFrom`, **`goalStatusFrom`** (the goal colored-state
  mapping over `phase`/`review_round`/`withheld_gate` + conditions), and **`goalActivityFrom`** (over the
  *folded* War-Log, not a raw query slice). **All derivation/aggregation lives in `domain/`+`hooks/`; `view/`
  stays props-only; no fifth `features/` layer**
  (the route main composes — P5-R7).
- **§28 honesty:** the Project surface renders run/goal state at its **native altitude** (a goal's
  Building/Reviewing/Blocked/Paused state, per-goal run liveness from the `Fleet` roster) — it performs **no
  cross-project aggregation** and **no client-derived "stalled" rollup** (that is the Hub's server-owned
  concern, BF-8). Cost is read via `Cost{Project}` (server-rolled), never client-summed.
- **BF-3 War-Log cold-seed (MODIFY `frontend-gateway`):** the gateway issues `RecentActivity{project,limit}`
  on a `(project, Fleet)` subscribe and folds each `ActivityRow` into the War-Log **through the same reducer**
  as live `Delta`s, **deduping the cold/live overlap by `(topic, seq)`** (the per-`(project, Fleet)` seq the
  live stream carries, oldest→newest). The deployed OrchestratorSurface dock then renders the seeded tail on
  cold load instead of "No recent activity yet". The backend half (the `RecentActivity` query + `ActivityRow`)
  is already deployed (BF-3 closed); this is the gateway consumption wiring the gateway spec already mandates
  ("the gateway owns query issuance for the seed").

### Out of scope (homed)

- **Hub §11** — its own later changes `add-workspace-rollup` [backend, BF-8] → `add-hub-surface` (§28-clean
  server-owned rollup). The Hub molecules (`MetricsRow`, `ProjectCard`, `GoalPreviewRow`) build there.
- **The New-goal modal** the `+New-goal` affordance opens — change (4) `add-goal-creation-flow`. The
  affordance renders here; its target lands there.
- **Promoting `phase-progress-underline` to a shared primitive** — it's a single-consumer `view/` molecule
  now; promote it on the Goal screen's 2nd use (change 5), per R13/ADR-025 (don't retrofit into change (1)).

## Impact

- **New spec:** `frontend-project-surface`. **Modified spec:** `frontend-gateway` (the War-Log cold-seed fold
  + `(topic,seq)` dedup).
- **Affected code:** `app/src/routes/mains.tsx` (`ProjectMain` placeholder → the real surface, direct cutover),
  `app/src/view/components/**` (new props-only `GoalCard`/`ActivityFeed`/`PhaseProgressUnderline`/
  `GoalHistoryTable`/`CostRollupPill` molecules + stories + tests), `app/src/hooks/**` (`useProject`/
  `useGoals`/`useGoalHistory`/`useCost`), `app/src/domain/queries.ts` (the new selectors),
  `app/src/gateway/{gateway,fold,war-log}.ts` (the RecentActivity seed-issue + cold fold + dedup). **No wire
  change, no new deps.**
- **Gates:** the BF-3 fold dedup table-test (cold/live overlap → one entry, oldest→newest); the §28/no-client-
  aggregation gate (no `domain/`/`hooks/` code sums `RunState.Stalled` into a project/workspace count); the
  **no-new-`QueryKind`** split gate (Project §13 introduces no wire variant); dep-cruiser clean (props-only
  `view/`; gateway sole `@orc/protocol` importer); Storybook VR + axe per new molecule; both-viewport
  Playwright vs the `fake-agent` daemon; `tsc`/`lint`/`build`; `no-v1-survivors`.
