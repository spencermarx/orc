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
- **Restart-idempotent rollups (anchored to deployed primitives).** Idempotency binds to existing
  mechanisms, not a bespoke scheme: **(persisted)** a per-turn idempotency key + unique constraint;
  **(projected)** a deterministic fold over the activity-log total order, inheriting `read-projections`'
  "rebuild == incremental" + a projection version.
- **Budgets are governance, escalating through the one chokepoint.** Workspace monthly cap + per-project
  caps (tighter governs) + a soft **alert threshold** (% → Inbox notice, no pause). At a **hard cap**, cost
  emits a typed **`BudgetExceeded`** fact the **engine ingests** → pause the fleet + **`ESCALATION`**
  (reusing the existing condition — **no tenth condition kind**, the nine-condition domain model stands),
  via 3a's single safety-net chokepoint. The hard cap is the only path by which cost influences
  orchestration state; all other cost figures are inert data (the amber-meter render rule is a Phase-4–5
  downstream obligation, not a 3c requirement).

## Risks / Trade-offs

- **Risk:** restart double-count (the most user-visible number). *Mitigation:* the per-turn idempotency key
  on ingest; tested by re-ingesting a transcript after a restart and asserting unchanged rollups.
- **Risk:** faking $0 for non-telemetry harnesses erodes trust. *Mitigation:* the union forces an explicit
  `Unavailable`; a test asserts no `$0` is fabricated.

## Migration Plan

Direct cutover, additive on 3a + Phase 0/1/2. Cost rollup tables (if persisted) land via a Phase-2-style
versioned-step migration; any wire types via `ts-rs` + drift gate.

## Open Questions

- Whether rollups are persisted (a cost table) or projected from the activity log — settle in the t-spec
  (the requirement fixes idempotency + the FK chain + the availability union either way).
