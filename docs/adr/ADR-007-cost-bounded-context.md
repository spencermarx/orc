# ADR-007: Cost as a bounded context

- **Status:** Accepted — **realized in Phase 3c** (`add-rewrite-phase-3c-cost`)
- **Source of truth:** the [`cost` spec](../../openspec/specs/cost/spec.md) +
  [`dispatch` spec](../../openspec/specs/dispatch/spec.md)
- **Supplements:** [high-level plan §5.3 / §27](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
Cost telemetry has its own grain, idempotency, and availability semantics that should not leak into
the core engine.

## Decision
Keep cost as its **own bounded context** (`cost/`): an FK rollup chain, restart-idempotent ingestion,
and availability typed as a `Known | Estimated | Unavailable` union.

## Realization (Phase 3c — three re-grounded premises corrected)
- **The rollup chain is `Run → Bead → Goal → Project → Workspace`** (not `session → bead → goal`):
  `RunId` is the leaf, the chain terminates at the **Workspace** (the monthly-cap level). `orc-cost`
  is **protocol-only** pure logic (`aggregate` + `evaluate`); the persisted `cost_turn` leaf and the
  `SUM` rollups (up `run_binding.project_id → project.workspace`) are the store's; the wiring is the
  shell's — cost never imports the engine and never blocks the pure fold.
- **Cost rides the deployed observation channel, persisted (v6→v7), restart-idempotent.** A new typed
  `CostObserved` fact is classified by the supervisor off the **same transcript** liveness reads
  (`CostSource::Transcript`; cost opens no second harness reader). The `cost_turn(run, turn_index, …)`
  **primary key** is the idempotency backstop — a re-read transcript after a restart never
  double-counts. Availability is the honest union (`Unavailable` carries **no** number — never a
  fabricated `$0`).
- **A budget cap is an open `ESCALATION` condition with a typed `cause`, enforced by a `ready()`
  circuit-breaker — NOT a `GateKind`.** This is the most subtle decision and is recorded below.

## Budget pause = an open condition with an autonomous release (NOT a `GateKind`)
A budget cap pauses dispatch as an **open `ESCALATION{cause:Budget}` condition** on the scope
(`EntityRef::Project|Workspace`); `ready()` gains a **scope-level circuit-breaker** consulting it
(evaluated before the per-bead slot loop), **composing with** — not replacing — M2's per-bead
`GateKind::Dispatch` withhold. It is deliberately **not** a `GateKind::Budget` (`GATE_KINDS` stays 5)
because the **release semantics differ**: a budget clears **autonomously** (cost re-evaluates spend
vs the new-month/raised cap → emits `BudgetCleared` → the engine `ResolveCondition`s it via
`EscalationHandled`), **never** by a human `Approve` — and it is **per-scope**, which would collide
with M2's at-most-one-gate-per-entity invariant. The typed `cause` (a `protocol`-side `ConditionCause`,
the wire/store projection of the engine's `SafetyTrigger` — the engine type never leaks into
`protocol`) is persisted (`condition.cause`, v7) so the pause survives a restart (hydration rebuilds
the open condition + its cause before the boot `EvaluateReady`). `CONDITION_KINDS` stays **9** — the
cause is a separate typed projection, not a 10th kind.

## Seam (config resolution — M1)
The context's **budget inputs now exist**: the
[`config-resolution` spec](../../openspec/specs/config-resolution/spec.md) defines the
`BudgetConfig` slice (the workspace monthly cap — root-tier-only — per-project caps, the alert
threshold), produced by the one `.orc/config` loader. Phase 3c consumes this slice; it never grows
its own loader.

## Realization (the wall-clock month window + time-driven re-evaluation — `close-homeless-backend-gaps`)
The autonomous release described above is now **real on a wall clock**. The workspace monthly cap is
evaluated over the **current UTC calendar month**: `cost_turn.at_ms` is stamped from the store's
injected `Clock` (not the supervisor's uptime-relative observation time), and the month-floor
`since_ms` is computed **as data** via `orc_cost::utc_month_floor_ms(clock_now)` (pure civil-calendar
math — no ambient `SystemTime`, preserving cost's no-clock discipline). Re-evaluation gains a
**time-driven trigger in addition to spend-driven**: a low-frequency watchdog tick (the same
`tokio::time::interval` cadence the supervisor uses) runs a **directly-callable** `reevaluate_budgets`
pass that recomputes each scope's spend over its current window and emits `BudgetCleared` for any open
budget scope now under cap — so a **month roll or a raised cap un-pauses an idle fleet with no new
telemetry**, the gap a spend-only trigger leaves open. Idempotent (reuses the open-escalation `paused`
guard). `GATE_KINDS` stays 5 — a budget pause is still a condition, never a gate.

## Realization (Phase 4 — cost reaches the read surface + the soft alert becomes a real condition — `add-ui-read-projections`)
The cost context gains its **UI read/query/event surface** without growing new persistence (see the
ADDED/MODIFIED [`cost`](../../openspec/specs/cost/spec.md) requirements):
- **`Cost{scope: EntityRef}` query → `CostRollup`:** the honest `CostFigure` availability union + the
  applicable **cap + alert threshold** (from the resolved `BudgetConfig`) in one read, so the meter
  renders "spend vs cap". Computed by `SUM`ing the persisted `cost_turn` leaf up the entity chain
  (Run → Bead → Goal → Project → Workspace) — **no new cost tables**; `Unavailable` when no
  Known/Estimated telemetry contributed (never a fabricated `$0`).
- **`CostUpdated{scope, spend}` Fleet delta** at a bounded **~10s cadence (never per-token)**, carrying
  the spend figure (dollars + tokens) only — the near-static cap/threshold ride the query result, not
  the high-frequency stream. Emitted for project/goal/bead scope; **workspace cost is cross-project and
  query-only**.
- **The soft budget alert is now a real `BudgetAlert` FYI condition**, not the deployed
  `tracing::info!(... "Inbox surfacing is Phase-4")` stub: a **non-pausing** Inbox notice (`cause =
  Budget`, `InboxNotice` routing) emitted **at most once while open** when spend enters the alerting
  band, and resolved via `BudgetAlertCleared` whenever the scope is **not alerting — spend `Within` OR
  `Exceeded`** (so a hard-cap crossing never strands it; the pausing `Escalation` takes over).
  `CONDITION_KINDS` moves **9 → 10** (the "stays 9" notes above are superseded — modeling the soft
  alert's surfacing as the 10th kind is this change's decision). See [ADR-003](ADR-003-conditions-as-data.md).
- A point-in-time **`final_cost` snapshot** is persisted in the v8 `goal_outcome` record at goal
  completion (a live `Cost{Goal}` MAY later diverge if cost is re-ingested post-completion — Goal
  History reports the snapshot).

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
