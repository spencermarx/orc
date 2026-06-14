# Tasks — Phase 3c: Cost bounded context

> Re-grounded against post-M1/M2/continuity deployed code. **Consume, don't re-add:** the `BudgetExceeded`
> event + fold arm + `SafetyTrigger::Budget` (3a), `CostSource`/`cost_source()` (P1/M1), the `BudgetConfig`
> slice (config-resolution), the `run_signal_cursor` + hydration boot slot (continuity). **3c-owned net-new:**
> the typed `ConditionCause`, the `CostObserved`/`BudgetCleared` facts, the `ready()` budget circuit-breaker,
> the persisted cost tables. Cost never blocks the pure fold. Real collaborators + virtualized `Clock`; no sleeps.

## 1. Telemetry ingest (CostObserved) + availability union
- [x] 1.1 The supervisor classifies **`CostObserved`** (modeled as `CostObserved{run, turn_index, figure}`) off the **transcript** via `observe_costs` (reusing the deployed `CostSource`/`cost_source()` gate); the `AgentHost::costs` method reads the **same** transcript liveness reads — cost **opens no second harness file**.
- [x] 1.2 Ingest into per-turn **cost + token** figures (`CostFigure::{Known|Estimated|Unavailable}` — both retained; `Unavailable` carries **no** number, so a $0 is unrepresentable; all three arms tested in `orc-cost` + the supervisor classifier). Re-offered every tick; the per-turn PK dedupes.
- [x] 1.3 `orc-cost` `aggregate()` rolls per-run figures into a scope total with an honest availability (Known only if all-known; any estimate taints to Estimated).

## 2. Persisted rollups (v6→v7), riding the deployed cursor
- [x] 2.1 **Persisted `cost_turn`** leaf (the contiguous **`v6→v7`** step — `target_version`/the migrate asserts advanced; `migrations/CHANGELOG.md` entry) keyed by `(run, turn_index)`; rollups `SUM` up the **Run→Project→Workspace** FK chain via `run_binding.project_id`→`project.workspace` (`project_spend_usd`/`workspace_spend_usd`).
- [x] 2.2 Restart-idempotency rides the **per-turn unique constraint** (the `(run, turn_index)` PK) as the load-bearing backstop — composing with the deployed `run_signal_cursor` (no second cursor); tested: re-ingesting a turn → unchanged rollups.

## 3. Budgets from `BudgetConfig`
- [x] 3.1 Read the deployed **`BudgetConfig`** slice (the tighter applicable cap governs). `BudgetConfig` **moved into `protocol`** so the cost crate stays `protocol`-only — **no `orc-api`→cost dependency**; the resolved slice is seeded on `Inner` like the roster.
- [x] 3.2 The **soft alert threshold** (% of a cap) → `BudgetStatus::Alerting` → a notice **without pausing**, distinct from the hard cap. *(The Inbox row that surfaces it is Phase-4 rendering; the threshold is detected + logged today.)*

## 4. Budget enforcement = open condition + circuit-breaker (the re-grounding core)
- [x] 4.1 The **typed `cause`**: a `protocol`-side **`ConditionCause`** enum (the wire/store projection of `SafetyTrigger`; the engine type never leaks into `protocol`) threaded through `Condition` + `EmitCondition` + `ConditionEmitted` + the **v7 `condition.cause` column** + the hydration `conditions` projection + the engine's `open_budget_scopes` projection + `safety_net`. `CONDITION_KINDS` stays **9**. *(The Inbox read-model cause column is Phase-4.)*
- [x] 4.2 At a hard cap, cost emits the deployed **`BudgetExceeded`** → the engine emits one `ESCALATION{cause:Budget}` on the scope through the single chokepoint (the `govern_budget` edge produces it on the Within→Exceeded transition).
- [x] 4.3 **`ready()` budget circuit-breaker**: a scope-level early return when `budget_paused` (an open `ESCALATION{cause:Budget}` on the project **or its workspace**), evaluated **before** the per-bead slot loop — composing with M2's per-bead `GateKind::Dispatch` withhold. The `gate.rs` doc comment is corrected (3c adds no `GateKind`).
- [x] 4.4 The **autonomous un-pause**: `govern_budget` emits **`BudgetCleared`** on the Exceeded→Within transition → the engine folds it to `ResolveCondition(EscalationHandled)` — **never** a human `Approve`. Boot enforcement is automatic (hydration rebuilds the open condition + its cause before `EvaluateReady`).

## 5. Wire + validation
- [x] 5.1 New wire types (`ConditionCause`, `CostObserved`, `CostFigure`/`CostFigureTag`, `BudgetConfig`; the `Condition`/`EmitCondition`/`ConditionEmitted` cause field) — companion `*Tag`+`ALL`, `ts-rs` regen, drift/round-trip/`never`-default + exhaustiveness gates green. (`BudgetCleared` is engine-internal — off `EventKind`/the wire — like `BudgetExceeded`.)
- [x] 5.2 `openspec validate add-rewrite-phase-3c-cost --strict` ✓; `cargo fmt --check` + `clippy -D warnings` clean; all Rust lanes green. The **end-to-end harness test** `a_budget_cap_circuit_breaks_dispatch_end_to_end` drives a fake-agent that burns transcript cost past a `$0.01` cap on real tmux → the classify→persist→rollup→evaluate→`BudgetExceeded`→`ESCALATION{cause:Budget}` pipeline fires end to end (via a new fake-agent `Usage` step).
- [x] 5.3 **ADR-007** updated (Accepted/realized + the `Run→…→Workspace` rollup + the **budget-pause = open condition with autonomous release, no `GateKind::Budget`** note); `migrations/CHANGELOG.md` v6→v7 entry.
