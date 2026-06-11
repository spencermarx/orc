# Tasks — Phase 3c: Cost bounded context

> Builds on `add-rewrite-phase-3a-orchestration-core` (the `BudgetExceeded` ingestion seam) +
> `add-config-resolution` (the `BudgetConfig` slice) + the Phase-2 entity hierarchy. Board-corrected: the
> supervisor emits typed **`CostObserved`** facts (cost never opens harness files); rollups are
> **PERSISTED** (the projected arm is struck — the per-project log can't fold a workspace rollup); **the
> open condition IS the pause** (no budget-paused boolean; restart-survival by construction). Fleshes
> `daemon/cost` from its stub; never blocks the pure fold. Real collaborators + `fake-agent` +
> virtualized `Clock`; no sleeps.

## 1. Typed telemetry facts + availability union
- [ ] 1.1 The **supervisor/adapter** emits **`CostObserved{run, tokens, cost, source}`** on the observation channel (Claude: derived from the transcript it already reads); **cost subscribes to typed facts only** — it never opens a harness file (dependency footprint stays `protocol`-only).
- [ ] 1.2 Ingest into per-run **cost + token** figures; retain **both** through rollup ($/tokens selection is a pure read).
- [ ] 1.3 Availability as **`Known | Estimated | Unavailable`** (never `$0`/nullable): no fact → `Unavailable`; derived → `Estimated` (flagged); real → `Known`. All three arms tested.
- [ ] 1.4 The live aggregate updates on an **honest bounded cadence** (~10s) from real facts, never per-token interpolation.

## 2. Persisted, restart-idempotent rollups (board-decided: PERSIST)
- [ ] 2.1 **Cost tables** via a versioned-step migration: per-turn figures keyed by a **natural per-turn idempotency key + unique constraint**; rollup rows per **Run → Bead → Goal → Project → Workspace** (workspace = the monthly-cap level; the per-project activity log cannot fold a cross-project rollup — hence persisted).
- [ ] 2.2 Restart re-ingest test: rollups unchanged (the unique constraint absorbs duplicates); boot-time budget evaluation is an indexed read **before dispatch resumes**.

## 3. Budget caps + alert threshold (config from `BudgetConfig`)
- [ ] 3.1 The **workspace monthly cap** (root-tier config) + **per-project caps** (the tighter applicable cap governs), read from the resolved `BudgetConfig` slice.
- [ ] 3.2 The **soft alert threshold** (% of a cap → an **Inbox notice without pausing**), distinct from the hard cap.
- [ ] 3.3 **Enforcement = the open condition**: at a hard cap, emit `BudgetExceeded` → the engine (3a chokepoint) emits **one `ESCALATION` carrying a typed `cause` (the `SafetyTrigger`, persisted on the condition row — data, not a detail string)**. **No budget-paused boolean exists.**
- [ ] 3.4 **Dispatch consults the open-condition query** ("open `ESCALATION{cause: Budget}` on the scope") and ceases new launches while open — incl. **across a restart** (the row persists); **resolving the condition is the un-pause**. Running agents unaffected.

## 4. Wire + validation
- [ ] 4.1 `CostObserved` / availability / `BudgetExceeded` types + the typed condition `cause` (companion `*Tag` + `ALL` where wire-crossing; coordinated with 3a §1.5); `ts-rs` regen; drift + round-trip + `never`-default gates green.
- [ ] 4.2 `openspec validate add-rewrite-phase-3c-cost --strict`; `cargo fmt --check` + `clippy -D warnings`; all lanes + gates green.
- [ ] 4.3 `migrations/CHANGELOG.md` (the cost tables + the condition `cause` column) and link **ADR-007** to the deployed 3c spec (unconditionally).
