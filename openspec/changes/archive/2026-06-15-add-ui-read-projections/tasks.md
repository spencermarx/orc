# Tasks — Add the UI read-projection surface

Ordered so the store migration lands first, then each gap is a small query (+ optional delta) verifiable in
isolation. Every wire change carries companion `*Tag` + `ALL` and regenerates via `ts-rs` under the drift
gate + round-trip + `never`-default tests. Real-collaborator tests (real SQLite temp DBs, `fake-agent`,
`wait_until`, no sleeps).

## 1. The v7 → v8 store migration (foundation)

- [x] 1.1 Add `created_at` to `bead` + `goal` (G7), **`NOT NULL` with a backfill from each entity's first
  `activity_log` timestamp** for existing rows (v5 precedent — no NULL typed hole); `migrations/CHANGELOG.md`.
- [x] 1.2 Add the **`goal_outcome`** table (result, merged flag, PR/merge id, timestamp, **point-in-time
  `final_cost` snapshot**) (G10); persist it in the goal delivery/abandon transaction.
- [x] 1.3 Add a nullable **`caused_by` `CorrelationId`** column on `activity_log` (G16, provenance — see §6.1)
  and a **`cause` column on the `inbox` projection** with an **`INBOX_VERSION` bump** (G12; rebuild from log).
- [x] 1.4 Advance `target_version()` 7 → 8 and the `migrate` rebuild/round-trip assertions; test a v7→v8 open
  with the `created_at` backfill, the inbox rebuild, and no write-model data rewrite.

## 2. View-shape & projection fixes (read-projections + domain-model)

- [x] 2.1 **G6** — project the round-bearing `DomainStatus` on `BeadView` + `BeadStatusSet` (delete the
  `DomainStatusKind` erasure at status.rs:52); goal review round on `GoalView`. (read-projections owns the
  shape; review-loop the semantic.)
- [x] 2.2 **G7/G19** — surface `created_at` on `BeadView`/`GoalView` and the **worktree path** on `BeadView`.
- [x] 2.3 **G12** — stop dropping `Condition.cause` in the Inbox projection (projection.rs:39-42, 116-118);
  carry it on `InboxEntry`; split `needs_you` vs FYI sections.
- [x] 2.4 **G18** — add the goal involve-overrides + gate state to `GoalView` (columns exist).
- [x] 2.5 **G21** — project the merge/conflict state (from `merge_intent`) so the conflict-resolver
  card/pane renders conflicting/resolving/settled.
- [x] 2.6 Regenerate wire types; drift gate + round-trip green for the `DomainStatus` shape change.

## 3. Cold queries (read-projections + cost)

- [x] 3.1 **G1** — `QueryKind::Cost{scope: EntityRef}` → `CostRollup` (CostFigure + tokens + applicable
  cap/threshold), summing `cost_turn` rollups; no new cost tables. (cost)
- [x] 3.2 **G5** — `QueryKind::Plan{goal}` → the structured `Plan` (via `read_goal_plan`); `None` is a valid
  pre-synthesis result.
- [x] 3.3 **G8/G20** — `QueryKind::Roster{goal}` → `RosterEntry[]` over `run_binding` (run, role, entity,
  run state, **harness identity**).
- [x] 3.4 **G9** — `QueryKind::Dependencies{goal}` → bead-dependency edges over `bead_dependency`.
- [x] 3.5 **G10** — `QueryKind::GoalHistory{project}` → completed goals + `goal_outcome`.
- [x] 3.6 **G11** — `QueryKind::ConditionHistory{project}` → resolved conditions.
- [x] 3.7 **G4-read/G17** — `QueryKind::ProjectConfig{project}` → resolved UI-relevant settings: budget
  caps + alert threshold (read-only), lifecycle health settings (stall/restart timeouts, max-workers),
  posture, gate modes — from resolved config, not re-stored.
- [x] 3.8 Tests: each query returns the projected shape over a seeded real SQLite DB / resolved config.

## 4. Live deltas (wire-protocol + cost + review-loop)

- [x] 4.1 **G2** — emit `EventKind::CostUpdated{scope, spend, tokens}` on Fleet at a **bounded ~10s cadence
  (never per-token)**; spend+tokens only (no cap); project/goal/bead scope (workspace is query-only).
- [x] 4.2 **G5(live)** — emit `EventKind::PlanRevised{goal, plan}` **after** the plan artifact write
  completes (off the deployed `PlanArtifact` engine command).
- [x] 4.3 **G13** — emit `EventKind::ReviewVerdictReached{…, verdict, round}` when a reviewer returns a
  verdict (lift `ReviewVerdict` from marker-only to the wire). (review-loop)
- [x] 4.4 Tests: each delta is broadcast and folds onto the matching query snapshot (`wait_until`).

## 5. Budget alert as a condition (cost + condition-lifecycle + domain-model)

- [x] 5.1 **Routing axis (board D2 refine)** — make `Routing` a **three-variant enum
  `Inbox | InboxNotice | Ambient`**, orthogonal to `needs_you`; replace the deployed biconditional routing
  test with the one-directional invariant `needs_you == Yes ⟹ routing == Inbox` + a per-descriptor routing
  table test. Widen the inbox projection filter to admit `routing ∈ {Inbox, InboxNotice}`; keep the needs-you
  rollup keyed on `needs_you`.
- [x] 5.2 **G3** — add `ConditionKind::BudgetAlert` (`needs_you = Fyi`, `routing = InboxNotice`,
  `cause = Budget`, non-pausing) + a **10th `AutoResolveTrigger` (`BudgetAlertCleared`)** + the descriptor
  arm; `CONDITION_KINDS` 9 → 10 (+ companion Tag/ALL + wire enum). Advance the exhaustiveness tests
  (`there_are_exactly_nine_conditions` → 10; `exactly_six_conditions_need_you` stays 6).
- [x] 5.3 Add a **`cause` column to the `inbox` projection + bump `INBOX_VERSION`** (rebuild from log; cause
  is on `ConditionEmitted`) — part of the v8 step (§1).
- [x] 5.4 Replace the `tracing::info!` alert stub (server.rs:1415): the budget re-eval pass (server.rs ~1430)
  emits a `BudgetAlert` **at most once while open** (`open_exists`-guarded) when the scope is in the alerting
  band, and emits `ResolveCondition{BudgetAlertCleared}` whenever the scope is **not alerting** — i.e. spend
  is `Within` (drop / cap-raise / month-roll) **OR `Exceeded`** (so a hard-cap crossing doesn't strand the
  alert). Dispatch never pauses on `BudgetAlert`.
- [x] 5.5 Update `domain-model` to ten condition kinds + the orthogonal routing axis (G22 contradiction).
- [x] 5.6 Tests: one `BudgetAlert` emitted (no per-tick flapping); auto-resolves on drop; **escalate-through**
  (cross soft → cross hard → alert resolves + pausing `Escalation` raises; drop back → un-pause → no alert);
  `BudgetAlert` open does NOT pause dispatch; `InboxNotice` does not inflate the needs-you count.

## 6. Command correlation + lag resync (wire-protocol)

- [x] 6.1 **G16 (board D1 replace)** — `caused_by` is **War-Log provenance, not a UI reconciliation
  contract**: read-your-writes is the client's `CommandResult`-driven invalidate/refold (frontend; Applied →
  refold, Rejected → roll back), NOT a wait-for-the-delta-set. Add a nullable `caused_by` `CorrelationId`
  (minted from `Command.id` at the cascade root — NOT `idempotency_key`) on `activity_log`, threaded through
  the **imperative-shell post-commit re-feed under the connection lock** (never the pure fold, never inside
  `EventKind`), echoed on `Delta`. Autonomous/liveness/agent-output events carry NULL. Tests: a command's
  effects share one `caused_by` (the lock serializes cascades — assert two concurrent commands partition
  cleanly); a `Duplicate` redelivery appends nothing and retains the original id; rebuild==incremental holds
  (caused_by inert).
- [x] 6.2 **G15** — track `Hub` lag **per `(project, topic)`** (not one connection bool); send
  `ServerMessage::Resync{project, topic, from}` on a drop. Per-topic semantics: Fleet → client re-subscribes
  + daemon replays via `read_since`; AgentStream → honest "reconnected" seam (no replay; bytes are gone).
- [x] 6.3 Tests: a correlated cascade carries the id; a forced Fleet drop yields a `Resync` + cursor replay
  recovers the gap; a forced AgentStream drop yields a `Resync` + a surfaced seam (no false-complete buffer).

## 7. Validate

- [x] 7.1 `openspec validate add-ui-read-projections --strict` — resolve every issue.
- [x] 7.2 `cargo test --workspace` + `cargo clippy --workspace -- -D warnings`; `pnpm -r build` (wire drift
  gate + round-trip + `never`-default green); the `no-v1-survivors` gate green.
