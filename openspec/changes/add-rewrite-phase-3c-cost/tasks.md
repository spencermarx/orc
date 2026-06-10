# Tasks — Phase 3c: Cost bounded context

> Builds on `add-rewrite-phase-3a-orchestration-core` (agent/orchestration events + the `BudgetExceeded`
> ingestion seam) + the Phase-2 entity hierarchy (the rollup FK chain). Fleshes `daemon/cost` from its
> stub. Cost subscribes to events and never blocks the pure orchestration fold. Real collaborators +
> `fake-agent` + virtualized `Clock`; no sleeps.

## 1. Telemetry ingest + availability union
- [ ] 1.1 Ingest agent-CLI cost telemetry (**Claude-first**) into per-run **cost + token** figures; retain **both** through ingest/rollup (so a $/tokens unit selection is a pure read).
- [ ] 1.2 Model availability as a **`Known | Estimated | Unavailable`** union (never `$0`/nullable): non-telemetry → `Unavailable`; derived → `Estimated` (flagged); real → `Known`. Cover **all three arms** in tests.
- [ ] 1.3 The live aggregate updates on an **honest bounded cadence** (~10s) from real telemetry, never per-token interpolation.

## 2. Restart-idempotent rollups
- [ ] 2.1 Roll up along the deployed FK chain **Run → Bead → Goal → Project → Workspace** (leaf = `Run`/`AgentId`; terminate at Workspace — the monthly-cap level).
- [ ] 2.2 **Idempotency** bound to the deployed primitives: **(persisted)** per-turn key + unique constraint, OR **(projected)** a deterministic fold over the activity-log total order inheriting `read-projections`' rebuild==incremental + a projection version (settle persist-vs-project in design Open Q).

## 3. Budget caps + alert threshold
- [ ] 3.1 The **workspace monthly cap** + **per-project caps** (per-project scope; the tighter applicable cap governs).
- [ ] 3.2 The **soft alert threshold** (% of a cap → an **Inbox notice without pausing**), distinct from the hard cap.
- [ ] 3.3 **Budget enforcement seam**: at a hard cap, emit a typed **`BudgetExceeded`** fact the engine (3a) ingests → pause the fleet + `ESCALATION` (reuse the existing condition, no tenth kind), through the single safety-net chokepoint.

## 4. Wire + validation
- [ ] 4.1 Cost telemetry/availability/`BudgetExceeded` types (companion `*Tag` + `ALL` where they cross the wire; the `BudgetExceeded` fact is coordinated with 3a §1.5); regenerate `ts-rs`; drift + round-trip + `never`-default gates green.
- [ ] 4.2 `openspec validate add-rewrite-phase-3c-cost --strict`; `cargo fmt --check` + `clippy -D warnings`; all Rust + TS lanes + gates green.
- [ ] 4.3 Update `migrations/CHANGELOG.md` (if cost tables added) and link **ADR-007** (cost as a bounded context) to the now-deployed 3c spec (unconditionally).
