# Change: Add the UI read-projection surface (the Phase-4 backend predecessor)

## Why

The backend **orchestration** is complete — a goal runs the full lifecycle autonomously, interruption-proof.
But the Phase-4 architecture board, exploring the deployed code, found that the backend's **read/query/event
surface does not expose what the UI must render**. The daemon serves only **5 queries** (`DaemonStatus`,
`Projects`, `Inbox`, `Goals`, `Beads`) and streams **19 `EventKind` deltas** — and a grounded sweep of every
design-spec surface against that surface found **21 read-projection gaps** (18 from the sweep + 3 from this
proposal's own adversarial audit: bead worktree path, per-run harness identity, merge/conflict state) where
the UI has no data source.
The most load-bearing: **cost is never queryable or evented** (the cost meter, per-bead/goal/project spend,
and the entire Usage page have no source — `CostFigure`/`CostObserved` are orphan bindings); the **co-planning
board's `Plan` never crosses the wire** (plan.json is disk-only); the **review round is erased** before the
wire (`Reviewing · R2` is unrepresentable); the **soft budget alert is a `tracing::info!` stub** (3c
explicitly deferred "Inbox surfacing is Phase-4"); and there is **no bead/goal timestamp** at all (age is
unrepresentable). Per the mandate — *build the RIGHT thing the RIGHT way, RIGHT now, COMPLETELY* — this change
closes **every** read-projection gap before any frontend work, so the UI never hits a wall and never fakes or
mis-derives data the daemon must own. (This is the board's R1, plus the related R8 lag-signal and R9
command-correlation findings.)

The full grounded ledger of 21 gaps (G1–G21) with file:line evidence and dispositions is in `design.md`.

## What Changes

The design principle (deployed CQRS-lite, extended, not replaced): **every datum a UI surface renders SHALL
have a cold-query source AND, where it changes during a session, a live Fleet-delta source** — so a surface
hydrates from a query and stays current by folding deltas.

- **MODIFY/ADD `read-projections`** — the **query surface** every surface needs cold: `Cost{scope}`,
  `Plan{goal}`, `Roster{goal}` (incl. per-run **harness identity** — G20), `Dependencies{goal}`,
  `GoalHistory{project}`, `ConditionHistory{project}` (Inbox History), and `ProjectConfig{project}` (budget
  caps + health timeouts/max-workers, read-only — G4-read/G17); plus **view enrichments**: bead/goal
  `created_at` (age), the bead **worktree path** (G19), the **round-bearing `DomainStatus`** on `BeadView`
  (replacing the round-erased `DomainStatusKind`; this delta OWNS the shape), goal involve-overrides + gate
  state on `GoalView`, the **merge/conflict state** for the conflict-resolver surface (G21), and **stop
  dropping `Condition.cause`** in the Inbox projection.
- **MODIFY/ADD `wire-protocol`** — new Fleet `EventKind`s so live surfaces update: `CostUpdated{scope, spend,
  tokens}` (spend-only, ~10s bounded cadence; cap stays in the query), `PlanRevised{goal, plan}` (emitted
  after the artifact write), `ReviewVerdictReached{…}`; the **wire-shape change** to round-bearing
  `DomainStatus` on `BeadView` + `BeadStatusSet`; a **`Delta.caused_by` provenance field** — a distinct
  `CorrelationId` (from `Command.id`, NOT the dedup `idempotency_key`) for the War Log to attribute a fan-out
  to its action, threaded through the imperative-shell cascade only (never the pure fold). Per the board's
  D1 deliberation this is **provenance, not an optimistic-reconciliation contract** — read-your-writes is the
  client's synchronous `CommandResult` invalidate/refold (the localhost daemon's authoritative deltas are
  near-instant; a "wait for the full `caused_by` set" contract has no honest terminator) — R9; and a
  **`Resync{project, topic, from}` server message** with **per-`(project,topic)`
  lag tracking** and **per-topic semantics** (Fleet replays from cursor; AgentStream is a non-replayable
  honest seam), driven by the already-tracked-but-unread `Hub` lag flag, closing the silent drop-on-lag — R8.
  All new/changed wire types carry companion `*Tag` + `ALL` and regenerate via `ts-rs` under the drift gate +
  round-trip + `never`-default tests.
- **MODIFY/ADD `cost`** — a **`Cost{scope}` rollup query** returning the honest `CostFigure` availability
  union + tokens at any entity level (reusing the persisted `cost_turn` rollups — no new cost tables) **with
  the applicable cap + alert threshold** (so the meter is "spend vs cap" in one read); a **low-cadence
  `CostUpdated` Fleet delta**; and the **soft budget alert surfaced as a Condition** (FYI, non-pausing,
  auto-resolving) — realizing the 3c-deferred "Inbox notice without pausing," distinct from the hard-cap
  ESCALATION.
- **MODIFY/ADD `condition-lifecycle`** — a **`BudgetAlert` FYI condition kind** (non-pausing, `needs_you=false`,
  with a matching **10th `AutoResolveTrigger` `BudgetAlertCleared`** + descriptor arm) — `CONDITION_KINDS`
  9 → 10 (3c deferred soft-alert *surfacing* to Phase 4; modeling it as the 10th kind is this change's
  decision). Per the board's D2 deliberation, **`routing` becomes a first-class axis orthogonal to
  `needs_you`** — a 3-variant enum `Inbox | InboxNotice | Ambient`, with the total invariant `needs_you ⟹
  Inbox` (not a relaxed biconditional); `BudgetAlert` declares `(Fyi, InboxNotice)`. The alert emits **at most
  once while open** and **clears whenever not alerting** (spend `Within` OR `Exceeded`, so a hard-cap crossing
  doesn't strand it). The **Inbox projection carries `cause`** (a new column + `INBOX_VERSION` rebuild); and
  **resolved conditions are queryable** (History).
- **MODIFY/ADD `domain-model`** — the source-of-truth count moves to **ten condition kinds** (`BudgetAlert`),
  data-driven descriptor + companion tags, so the deployed "nine condition kinds" assertions no longer
  contradict reality.
- **MODIFY/ADD `review-loop`** — the **review round is surfaced** (semantic owner; the `BeadView`/`GoalView`
  shape is owned by `read-projections`) and the **`ReviewVerdict` reaches the wire** as `ReviewVerdictReached`
  (the Session "Changes requested · round N" line), instead of being an internal marker only.
- **MODIFY/ADD `state-store`** — the **contiguous `v7 → v8` migration**: `created_at` on `bead` + `goal`
  (**NOT NULL, backfilled** from each entity's first activity-log timestamp); a **`goal_outcome` record**
  (merged, PR number, delivered/abandoned, timestamp, **point-in-time `final_cost` snapshot**) backing
  `GoalHistory`; and the **`caused_by` (Command.id)** column on `activity_log`, written across a command's
  whole synchronous fold cascade so the resulting `Delta`s echo it.

## Impact

- **Deployed specs touched (all MODIFY + ADD; no new top-level capability):** `read-projections`,
  `wire-protocol`, `cost`, `condition-lifecycle`, `domain-model`, `review-loop`, `state-store`.
  Cross-references: `co-planning-board` (its `Plan` artifact now has a query/event), `lifecycle-engine` (the
  cost-delta + correlation emission points), `config-resolution` (the `ProjectConfig` read projects resolved
  config; editing it stays a Phase-5 Settings + config-write concern).
- **Store migration:** one contiguous **v7 → v8** step (`target_version()` 7 → 8; `migrations/CHANGELOG.md`
  entry; the `migrate` assertions advance). Adds columns/a table; no data rewrite.
- **Wire-shape changes (not just additive arms) — drift-gate + round-trip impact:** `BeadView.status` and
  `BeadStatusSet` switch `DomainStatusKind` → round-bearing `DomainStatus`; `Delta` gains a correlation field;
  `WireError`/`ServerMessage` gains `Resync`. Direct cutover — the erased `DomainStatusKind` projection is
  deleted, not dual-kept.
- **Reused, do NOT re-add:** the persisted `cost_turn` rollups + `project_spend_usd`/`workspace_spend_usd`
  readers (3c); the `run_binding` (role/entity) + `bead_dependency` tables (queried, not migrated); the
  `condition` table + `ConditionCause` (3c); `read_goal_plan`/`render_plan_md` (the plan query reads the
  deployed disk artifact; the client renders md from the structured `Plan`); the `Hub::is_lagged` flag
  (hub.rs:82, already tracked, never consumed); the Fleet Subscribe/Snapshot/Delta machinery.
- **Out of scope (explicitly homed, not closed here):** **editing** budget caps / any config from the UI is a
  **Phase-5 Settings surface + a config-write seam** (config files remain the source of truth per
  `config-resolution`; this change only *reads* the resolved `BudgetConfig`); all UI rendering (Phase 4–5);
  the unbounded-cold-War-Log-replay perf concern (homed to Phase 8 with retention + `Seq` widening — the War
  Log stays "client-folds Fleet," no history query, by design).
- **Sequencing:** this is **Phase-4 change 0** — the predecessor that unblocks the design-system → Domain →
  primitives → shell sequence. The frontend consumes the surface it adds.
