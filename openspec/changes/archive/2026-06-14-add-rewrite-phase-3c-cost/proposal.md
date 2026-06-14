# Change: Cost bounded context (Phase 3c)

## Why

Cost is its own bounded context (design spec §27): Orc meters real spend from agent-CLI telemetry, rolls it
up the entity subtree, and governs it with budgets — never blocking the pure orchestration fold. A
re-grounding audit against the post-M1/M2/continuity deployed code found three premises to correct (below);
the core architecture (cost-as-context, the availability union, persisted FK rollups, the single-chokepoint
escalation, the open-condition pause) survives intact.

## What Changes

- **ADD `cost`** — telemetry ingest into per-run **cost + token** figures (both retained; availability
  `Known | Estimated | Unavailable`, never `$0`/nullable; ~10s cadence), via a new typed **`CostObserved`**
  fact riding the **deployed `observe_domain_signal` channel + `CostSource`** (cost never opens a harness
  file); **persisted, restart-idempotent rollups** Run→Bead→Goal→Project→Workspace (a **v6→v7** migration;
  ingest **rides the deployed `run_signal_cursor`** + a per-turn unique-constraint backstop); **budgets**
  from the deployed **`BudgetConfig`** slice (workspace monthly cap, per-project caps, alert threshold);
  and **budget enforcement as an open condition**: cost emits the **already-deployed `BudgetExceeded`** →
  the engine escalates one `ESCALATION` **carrying a 3c-added typed `cause`**; **`ready()` consults the
  open budget escalation as a scope-level circuit-breaker** (composing with — not replacing — M2's per-bead
  dispatch gate); the un-pause is **autonomous** (cost emits `BudgetCleared` → `ResolveCondition`), never a
  human `Approve`.
- **ADD to deployed `dispatch`** — the scope-level open-budget-`ESCALATION` circuit-breaker in `ready()`.

## Impact

- **New capability (spec):** `cost`. **Deployed spec extended (ADDED):** `dispatch`.
- **3c-owned net-new (the re-grounding correction):** the **typed condition `cause`** — a **`protocol`-side
  `ConditionCause` enum** (the wire/store-safe projection of the engine's `SafetyTrigger`; the engine type
  does NOT leak into `protocol`) threaded through `Condition` + `EmitCondition` + the `condition` table
  (v7) + the hydration `conditions` projection + the read model + `safety_net`. (Deployed today,
  `SafetyTrigger::Budget` is only a **detail string** — M2 did not add a cause.) The `ready()` budget
  circuit-breaker is also net-new (the deployed `ready()` consults no condition — budget-pause is currently
  a **no-op for dispatch**).
- **Already-deployed (consume, do NOT re-add):** the `BudgetExceeded` `EngineEvent` + its fold arm +
  `SafetyTrigger::Budget` (3a); `CostSource::{Transcript, Unavailable}` + `HarnessAdapter::cost_source()`
  (Phase 1/M1); the `BudgetConfig` slice (config-resolution); the `run_signal_cursor` + hydration boot slot
  (continuity).
- **Implementation:** `daemon/cost` (fleshed from its stub — consumes `CostObserved` + `BudgetConfig`);
  `daemon/supervisor` (classify `CostObserved` off the transcript); `protocol` (`ConditionCause` +
  `CostObserved`/`BudgetCleared` types — companion `*Tag`+`ALL`, `ts-rs`, drift gates); `daemon/store` (the
  v7 cost tables + the `condition.cause` column + the hydration tuple); `daemon/engine` (the `ready()`
  budget guard; the `BudgetCleared`→`ResolveCondition` arm; the `cause` in `safety_net`/`EmitCondition`).
- **Depends on (all DEPLOYED):** 3a (the `BudgetExceeded` seam), `add-config-resolution` (`BudgetConfig`),
  `add-goal-review-gate` (the gates/dispatch shape it composes with), `add-restart-and-resume-continuity`
  (the hydration order + `run_signal_cursor` it rides), + the Phase-2 entity hierarchy.
- **Out of scope:** rendering Usage & cost / the budget meter (Phase 4–5) — this is the headless cost engine.
