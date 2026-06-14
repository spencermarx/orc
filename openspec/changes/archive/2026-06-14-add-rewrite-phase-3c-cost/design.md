## Context

Phase 3c — the cost bounded context. Scope: high-level plan §10 Phase 3 + §5.3 (cost as its own context,
ADR-007) + design spec §27. Split from the single Phase-3 change (decision (a)); depends on
`add-rewrite-phase-3a-orchestration-core` (the agent/orchestration events) and the Phase-2 entity hierarchy
(the rollup FK chain). The `daemon/cost` crate is currently a stub.

## Goals / Non-Goals

- **Goals:** ingest real agent-CLI cost telemetry (Claude first), with an honest availability union;
  roll it up Run→Bead→Goal→Project→Workspace idempotently; budgets (workspace monthly cap, per-project
  caps, a soft alert threshold) that pause + escalate at a hard cap.
- **Non-Goals:** rendering Usage & cost / budget meters (Phase 4–5); inventing cost for non-telemetry
  harnesses.

## Decisions

- **A separate bounded context (ADR-007).** Cost lives in `daemon/cost`, subscribing to entity/agent
  events; it never blocks the pure orchestration fold (it consumes events the engine/store emit).
- **Honest availability union.** Cost availability is `Known | Estimated | Unavailable` — never a `$0` or
  nullable float: non-telemetry → `Unavailable`, derived → `Estimated` (flagged), real → `Known` (all
  three arms tested). Both cost **and** tokens are retained (so a $/tokens unit selection is a pure read);
  the live aggregate advances on an honest ~10s cadence, never per-token interpolation.
- **The rollup chain (resolved).** Rollups fold along the deployed entity FK chain **Run → Bead → Goal →
  Project → Workspace** — `Run`/`AgentId` is the leaf (the informal "session"), and the chain terminates
  at **Workspace** (the monthly-cap level). This reconciles the inconsistent statements in §5.3 (3 levels)
  / §27 / the stub; §27's workspace terminus governs.
- **Restart-idempotent rollups, PERSISTED, riding the deployed cursor (re-grounding).** Persist the cost
  tables (the "projected" arm is struck — cost facts aren't in the activity log and the log's order is
  per-project, so a cross-project **workspace** rollup has nothing to fold over). Ingest **rides the
  deployed `run_signal_cursor`** for its consumption position (not a second cursor) + a per-turn unique
  constraint as the backstop. Migration is contiguous **v6 → v7** (advance the `target_version()`/migrate
  asserts).
- **Cost rides the deployed observation channel (re-grounding).** `CostObserved{run,tokens,cost,source}`
  is a new typed fact classified by the supervisor on the **deployed `observe_domain_signal` channel** off
  the transcript substrate it already reads (`CostSource`/`cost_source()` exist); cost subscribes to typed
  facts and never opens a harness file. `BudgetConfig` is config data the shell passes to cost as a slice;
  to keep cost `protocol`-only, `BudgetConfig` lives in `protocol` (not `orc-api`).
- **A budget cap is an open condition, NOT a gate (the key re-grounding decision).** Budget-pause stays the
  **open `ESCALATION{cause:Budget}`** condition on `EntityRef::Project|Workspace`; **`ready()` gains a
  scope-level circuit-breaker** consulting it (the deployed `ready()` consults no condition today — so
  budget-pause is currently a *no-op* for dispatch; this is the real fix). It **composes with** M2's
  per-bead `GateKind::Dispatch` withhold — it does **not** become a `GateKind::Budget`, because the release
  semantics differ (a budget clears autonomously on spend-drop/new-month/raised-cap, **never** by a human
  `Approve`) and it is per-scope (M2's at-most-one-gate-per-entity invariant would collide). The un-pause
  is a **`BudgetCleared`** fact cost emits on re-evaluation → `ResolveCondition` (no human in the loop).
- **The typed `cause` is 3c-owned (M2 did not add it).** Add a **`protocol`-side `ConditionCause`** enum
  (the wire/store-safe projection of the engine `SafetyTrigger` — the engine type must not leak into
  `protocol`) across `Condition` + `EmitCondition` + the v7 `condition.cause` column + the hydration
  `conditions` tuple + the read model + `safety_net`. `CONDITION_KINDS` stays **9** (reuse `Escalation`).
- **Boot budget enforcement is automatic.** Continuity's hydration already rebuilds open `condition` rows
  before the boot `EvaluateReady`; once the `condition.cause` is hydrated and `ready()` has the guard,
  boot-time budget enforcement falls out for free (no separate "evaluate budgets at boot" step) — the only
  boot-extra is cost optionally re-evaluating whether a now-under-cap escalation should auto-clear.

## Risks / Trade-offs

- **Risk:** restart double-count (the most user-visible number). *Mitigation:* the per-turn idempotency key
  on ingest; tested by re-ingesting a transcript after a restart and asserting unchanged rollups.
- **Risk:** faking $0 for non-telemetry harnesses erodes trust. *Mitigation:* the union forces an explicit
  `Unavailable`; a test asserts no `$0` is fabricated.

## Migration Plan

Direct cutover, additive on 3a + Phase 0/1/2. Cost rollup tables (if persisted) land via a Phase-2-style
versioned-step migration; any wire types via `ts-rs` + drift gate.

## Open Questions

- None blocking. Persisted-vs-projected is decided (persist); the budget-pause mechanism (open-condition
  circuit-breaker, not a gate) and its autonomous release are decided; the typed-cause ownership (3c) and
  home (`protocol::ConditionCause`) are decided. A one-line ADR (or the §27 ADR-007 note) should record the
  "budget-pause = open condition with autonomous release, no `GateKind::Budget`" decision given its subtlety.
