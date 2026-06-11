# Change: Cost bounded context (Phase 3c)

## Why

Cost is its own bounded context (design spec §27): Orc meters real spend from agent-CLI telemetry, rolls
it up the entity subtree, and governs it with budgets. It subscribes to entity/agent events and never
blocks the orchestration fold.

*(Phase 3 was split per review decision (a); this builds on `add-rewrite-phase-3a-orchestration-core` (the
orchestration events) and the Phase-2 entity hierarchy. The board is `add-rewrite-phase-3b-co-planning-board`.)*

## What Changes

- **ADD `cost`** — Claude-first telemetry ingest into per-run **cost + token** figures (both retained) with
  an honest **`Known | Estimated | Unavailable`** availability union (never `$0`/nullable) on an honest
  ~10s cadence; **restart-idempotent** rollups along the full FK chain **Run → Bead → Goal → Project →
  Workspace**; **budgets** — a workspace monthly cap, **per-project caps**, and a **soft alert threshold**
  (Inbox notice, no pause); and the **budget enforcement seam**: at a hard cap, a `BudgetExceeded` fact the
  engine ingests → pause + `ESCALATION` (reusing the existing condition).

## Impact

- **New capability (spec):** `cost`. **Deployed spec extended (ADDED requirement):** `dispatch` (dispatch
  consults the budget-paused state — how "pause the fleet" is mechanized).
- **Extended implementation (under existing requirements):** the `cost` crate (`daemon/cost` — fleshed from
  its stub) reading the **telemetry source** (Claude transcript JSONL, `CostSource::Transcript`); cost
  telemetry/availability types + the `BudgetExceeded` fact (companion `*Tag` + `ALL`; `ts-rs` + drift gate);
  the Phase-2 store gains cost rollup tables (versioned-step migration) if persistence is needed. The
  **nine-condition domain model is unchanged** — budget escalation **reuses `ESCALATION`** (no tenth
  condition); the engine ingests `BudgetExceeded`, sets a **budget-paused** state, and **dispatch consults
  it** to cease new launches (coordinated with 3a §1.5, the safety-net chokepoint).
- **Depends on:** `add-rewrite-phase-3a-orchestration-core` (the orchestration/agent events + the
  `BudgetExceeded` ingestion seam) and the Phase-2 entity hierarchy (the Run→…→Workspace rollup chain).
  **Out of scope:** rendering Usage & cost / the budget meter (Phase 4–5) — this is the headless cost engine.
