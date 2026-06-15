## Context

Phase-4 board audit (R1/R8/R9) → a grounded sweep of every design-spec surface (`Orc Design Specification.md`
§11–§28) against the deployed read surface (`server.rs` `run_query` 5 arms + 19 `EventKind`s) found 18
read-projection gaps. This change closes all 18. The backend is otherwise complete; this is purely the
**read/query/event projection** the UI consumes — the write model and orchestration are untouched.

## The design principle (the RIGHT way)

The deployed pattern is CQRS-lite: a query returns a **View** projected from the write/read model; Fleet
**deltas** stream typed `EventKind`s; the UI hydrates from a query and stays current by folding deltas. We
**extend** that pattern, we do not invent a new one:

> **Every datum a UI surface renders has a cold-query source AND, where it mutates during a session, a live
> Fleet-delta source.** A surface that can only be hydrated (never folded) is a bug; a mutation with no delta
> is a bug.

This keeps the frontend's anti-corruption gateway thin (board R5): it folds Snapshot+Deltas and derives — it
never invents data the daemon should own.

## The gap ledger (18 gaps → disposition)

| # | Gap (design §) | Disposition | Migration / wire |
|---|---|---|---|
| G1 | Cost not queryable at any level (§11,13,15,17,22,27) | **CLOSE** — `Cost{scope}` rollup query (CostFigure union + tokens + applicable cap/threshold) | no migration (SUM over `cost_turn`); new Query arm + `CostRollup` view |
| G2 | No live cost delta (§27) | **CLOSE** — `CostUpdated{scope,rollup}` Fleet event at ingest cadence | new `EventKind` + Tag |
| G3 | Soft budget alert is a `tracing` stub (§22,26,27) | **CLOSE** — emit a `BudgetAlert` FYI condition (non-pausing) | new `ConditionKind` (9→10) |
| G4 | Budget caps/threshold not readable (§22) | **CLOSE (read)** — returned in `CostRollup`; **WRITE deferred** to Phase-5 Settings + config-write seam | no migration (reads resolved `BudgetConfig`) |
| G5 | Plan content not on the wire (§16) | **CLOSE** — `Plan{goal}` query (reads `read_goal_plan`) + `PlanRevised{goal,plan}` event; client renders md | no migration (disk artifact stays); new Query + EventKind |
| G6 | Review round erased before the wire (§17.1,18) | **CLOSE** — project round-bearing `DomainStatus` on `BeadView`/`BeadStatusSet`; goal round on `GoalView` | **wire-shape change**; no migration (round columns exist) |
| G7 | No bead/goal timestamp → age unrepresentable (§11,13,17) | **CLOSE** — `created_at` columns; surface in views | **migration v8**; view fields |
| G8 | Roster (run→role→entity) not queryable cold (§15,16,18) | **CLOSE** — `Roster{goal}` query over `run_binding` | no migration; new Query + `RosterEntry` view |
| G9 | Dependency DAG not queryable cold (§17.2,18) | **CLOSE** — `Dependencies{goal}` query over `bead_dependency` | no migration; new Query + edge view |
| G10 | Goal History (result/PR/cost/when) absent (§13) | **CLOSE** — persist a delivery-outcome record + `GoalHistory{project}` query | **migration v8**; new Query + `GoalHistoryEntry` view |
| G11 | Resolved-condition history absent (§12,26) | **CLOSE** — `ConditionHistory{project}` over resolved rows | no migration; new Query arm |
| G12 | Inbox projection drops `Condition.cause` (§12,26) | **CLOSE** — stop dropping it (projection.rs:39-42) | no migration; no wire change (field exists) |
| G13 | Verdict not on the wire (§18) | **CLOSE** — `ReviewVerdictReached` event carrying `ReviewVerdict` | new `EventKind` + Tag |
| G14 | Reviewer/board roster + verdict count (§18) | **CLOSE (derived)** — from G8 + G13 | (covered) |
| G15 | Backpressure lag not signaled (R8, cross-cut) | **CLOSE** — `Resync` server message via `Hub::is_lagged` | new `ServerMessage` variant |
| G16 | Command→Delta correlation absent (R9, cross-cut) | **CLOSE** — carry `idempotency_key` on the `activity_log` row → echo on `Delta` | **migration v8**; `Delta` field |
| G17 | Health timeouts / max-workers not queryable (§28) | **CLOSE** — expose resolved per-project lifecycle config in a config view query | no migration (reads resolved config) |
| G18 | Goal involve-overrides + gate state not in `GoalView` (§25) | **CLOSE** — add `involve` + gate state (columns exist, unqueried) | no migration; view fields |
| G19 | Bead worktree path not on `BeadView` (§17.1,18 footer) | **CLOSE** — surface the authoritative worktree path on `BeadView` | no migration (record exists); view field |
| G20 | Per-run harness identity not queryable (§18,122) | **CLOSE** — `RosterEntry` carries the run's harness (which CLI) | no migration; view field |
| G21 | Merge/conflict state not a typed datum (§17.1,18 conflict-resolver) | **CLOSE** — project merge state from `merge_intent` | no migration; query/view |
| G22 | `domain-model` asserts "nine condition kinds" — contradicts the 10th (BudgetAlert) | **CLOSE** — `domain-model` delta moves the count to ten | no migration; source-model + wire |

(G19–G21 were surfaced by this proposal's own adversarial audit; G22 is the deployed-spec contradiction the
10th `ConditionKind` creates, which must be modified, not left dangling.)

## Design decisions (the forks, resolved)

- **Cost shape (G1/G2/G4).** `Cost{scope: EntityRef}` returns a `CostRollup { figure: CostFigure, tokens,
  cap: Option<Money>, alert_threshold, … }` — spend **and** the applicable cap/threshold in one **query**
  read, because the meter is intrinsically "spend vs cap." Rollups are SUMs over the persisted `cost_turn`
  leaf (Run→Bead→Goal→Project→Workspace), so **no new cost tables**. Live updates ride a **`CostUpdated{scope,
  spend, tokens}`** Fleet delta on a **bounded ~10s cadence (never per-token)** carrying **spend+tokens only**
  — the near-static cap/threshold are NOT re-shipped on the stream (audit fix). One ingest rolls to several
  scopes; the **project/goal/bead-scope deltas** are emitted (so a project meter moves on any contained
  ingest), while **workspace cost is cross-project** (no single project to key a per-`(project,topic)` Seq) and
  is **query-only** (`Cost{Workspace}`). `CostFigure`'s `Known|Estimated|Unavailable` union carries the honest
  "no telemetry · ‹harness›" state — never a fabricated $0.
- **Round-bearing status (G6) — a deliberate wire-shape change, direct cutover.** `DomainStatus` already
  carries `Reviewing{round}` (status.rs:17); it is flattened to `DomainStatusKind` (status.rs:52) before the
  wire. We project the **round-bearing `DomainStatus`** on `BeadView.status` and `BeadStatusSet`, and **delete
  the erasure**. The `SetBeadStatus` *command* is unaffected (round is engine-owned by the review fold). The
  goal review round rides a `GoalView` field. This touches the `wire-protocol` drift gate + round-trip tests.
- **Plan delivery (G5).** The plan stays the deployed **disk artifact** (`read_goal_plan`/`render_plan_md`,
  written by the daemon, read by the same daemon) — the `Plan{goal}` query reads it; `PlanRevised{goal,plan}`
  streams revisions. The wire carries the **structured `Plan`**; the **client renders `plan.md` from it**
  (board R13) — no `md` field on the wire, and the §16 "edit the plan" round-trip remains a Phase-5 concern
  (it consumes the existing `plan_edited` path).
- **Soft budget alert as a condition (G3/G22) — `CONDITION_KINDS` 9 → 10.** 3c deferred soft-alert
  *surfacing* to Phase 4 (the `tracing::info!(... "Inbox surfacing is Phase-4")` stub at server.rs:1415);
  modeling that surfacing as a **10th `ConditionKind::BudgetAlert`** is this change's decision (not a
  pre-ordained 3c plan). It is **FYI** (`needs_you=false`), **non-pausing** (NOT an ESCALATION — dispatch
  continues), carries `cause=Budget`. Because conditions resolve via a typed `AutoResolveTrigger`, the change
  adds the **10th trigger `BudgetAlertCleared`** + the `ConditionDescriptor` arm, and **advances the deployed
  exhaustiveness tests** (`there_are_exactly_nine_conditions`→10; `exactly_six_conditions_need_you` stays 6).
  **Routing (board D2 refine):** the board rejected "relax the `Fyi⇒Ambient` invariant to a disjunction" —
  `needs_you` and `routing` are **orthogonal axes** coincidentally locked today. So `Routing` becomes a
  first-class **3-variant enum `Inbox | InboxNotice | Ambient`** declared per descriptor, with the single
  **total invariant `needs_you == Yes ⟹ routing == Inbox`** (one-directional, strong — replacing the
  biconditional test); FYI kinds declare routing freely, and only `BudgetAlert` declares `InboxNotice`
  (`Capacity`/`PlanInvalidated` stay `Ambient`, pinned by a per-descriptor routing-table test). The inbox
  projection filter widens to `routing ∈ {Inbox, InboxNotice}` while the needs-you rollup stays `needs_you`-
  keyed (an `InboxNotice` never inflates the count). The inbox projection also gains a **`cause` column +
  `INBOX_VERSION` bump** (rebuild from log) so the §12 row shows its budget identity. **Emit/clear mechanics
  (board D2 mechanical):** the re-eval pass emits the alert **at most once while open** (`open_exists`-guarded)
  and resolves it whenever the scope is **not alerting** — spend `Within` **OR `Exceeded`** — so a hard-cap
  crossing doesn't **strand** an open `BudgetAlert` (the two budget conditions never collide: distinct
  `auto_resolve_on`). The **`domain-model` "nine condition kinds" requirements are modified to ten (G22)** and
  record the orthogonal routing axis — without that, a deployed spec contradicts the 10th kind. (The
  `AutoResolveTrigger`-per-kind 1:1 is a known modeling smell the board logged as a FUTURE consolidation; the
  10th matched pair is added in the deployed shape, not refactored here.)
- **Command→effect correlation (G16) — provenance, not optimistic reconciliation (board D1: REPLACE).** The
  board deliberated and corrected this decision. Two grounded findings drove it: (1) the "whole synchronous
  fold cascade in the same apply" is **mechanically false** — `build()` appends ONE direct event and commits;
  the multi-delta fan-out (gate-release → status → dispatch) is an **api-driven post-commit re-feed** across
  N independent transactions (`apply_entity` → `apply_engine_at` → `record_engine_event`), under the
  connection lock. (2) Optimistic full-cascade reconciliation is a **remote-systems pattern misapplied to a
  localhost daemon** (sub-ms, authoritative deltas), and "reconcile against the full `caused_by` set" has
  **no honest terminator** (when does a cascade end?) — a hang risk. **Decision:** read-your-writes is the
  client's synchronous **`CommandResult{Applied|Rejected|Duplicate}` invalidate/refold** (a frontend concern;
  Applied → refold, Rejected → roll back) — no per-delta UI contract. `caused_by` is kept ONLY as **War-Log
  provenance**: a distinct **`CorrelationId`** (minted from `Command.id` at the cascade root, **NOT** the
  dedup `idempotency_key`), threaded through the **imperative-shell cascade driver** (the post-commit re-feed
  under the lock) — **never the pure fold**, **never inside `EventKind`** (a sibling metadata column, inert to
  replay → rebuild==incremental holds), echoed on `Delta` so the client-folded War Log attributes a fan-out to
  its action. The lock serializes cascades, so stamping is unambiguous; a `Duplicate` redelivery appends
  nothing and keeps the original id; autonomous/liveness/agent-output events carry NULL.
- **Lag/resync (G15) — per-pair, per-topic-honest (audit fix).** The `Hub` lag flag is tracked **per
  `(project, topic)`** (not one connection bool, which is lossy — reset on any successful send), so a
  `Resync{project, topic, from}` names the actually-dropped pair. Semantics are **per topic**: `Fleet` is
  durable → re-`Subscribe{from}` replays via `read_since`; `AgentStream` is **never persisted** → Resync means
  "ephemeral output was missed, cannot be replayed" — the client shows an honest "reconnected" seam, never a
  false-complete scrollback. A dedicated `Resync` server message (not an overloaded `WireError`) consumes the
  deployed-but-unread lag flag; client-side `Seq` gap-detection is the belt-and-suspenders.
- **Timestamps + history (G7/G10) — backfilled, snapshot cost (audit fix).** `created_at` on `bead` + `goal`
  is **`NOT NULL` with a backfill** from each entity's first `activity_log` timestamp (its honest creation
  time) — following the v5 precedent that a NULL is a typed hole; age is representable for the installed base,
  not just new rows. A goal **`goal_outcome` record** (merged flag, PR number, delivered/abandoned, timestamp,
  and a **point-in-time `final_cost` snapshot**) is persisted **in the delivery/abandon transaction** and read
  by `GoalHistory{project}` — the §13 history table ("merged · PR#412", cost, when). `final_cost` is an
  explicit snapshot (the goal's runs may later be reaped); a live `Cost{Goal}` MAY diverge if cost is
  re-ingested post-completion — history reports the snapshot.
- **Plan delivery ordering (G5) — emit-after-write (audit fix).** `PlanRevised{goal, plan}` is emitted
  **after** the artifact write completes, so a folding client never references an unreadable artifact;
  `Plan{goal}` returning **absent** (pre-synthesis) is a valid state the UI handles.
- **Round-projection ownership (G6) — no double-home (audit fix).** The `BeadView.status` →
  round-bearing `DomainStatus` **wire/view shape is owned by `read-projections`/`wire-protocol`**;
  `review-loop` owns only the *semantic* (the round is bounded and surfaced) and cross-references the shape,
  rather than duplicating a field-level MODIFY.
- **Cold queries over existing tables (G8/G9/G11).** `Roster{goal}` (over `run_binding`), `Dependencies{goal}`
  (over `bead_dependency`), `ConditionHistory{project}` (over resolved `condition` rows) — all additive Query
  arms, no migration. They give every surface a cold-load source to complement the Fleet fold.
- **Config-derived reads (G4-read/G17/G18).** Budget caps/threshold, health timeouts/max-workers, and goal
  involve/gate state are all **resolved config or existing columns** — exposed via queries/view fields, never
  re-stored. Writing them (the editable Settings page) is a Phase-5 surface + a config-write seam, **homed,
  not closed here** (config files stay the source of truth per `config-resolution`).

## Migration plan

One contiguous **v7 → v8** step: `ALTER`/add `created_at` on `bead` + `goal`; a `goal_outcome` table (delivery
result); and an `idempotency_key` column on `activity_log` (nullable — old rows null). `target_version()`
7 → 8; `migrations/CHANGELOG.md` entry; the `migrate` round-trip/rebuild assertions advance. No data rewrite;
all additions are nullable/derived. Direct cutover — the round-erased `DomainStatusKind` projection and the
`tracing` alert stub are deleted in this change.

## Risks / Trade-offs

- **Wire-shape changes (G6, G16, G15)** ripple through the drift gate + round-trip + `never`-default tests and
  the generated TS. *Mitigation:* companion `*Tag`+`ALL` + `ts-rs` regen; the changes are mechanical and the
  tests are the gate.
- **Surface breadth (18 gaps).** *Mitigation:* they share one pattern (query + optional delta); `tasks.md`
  groups them so each is small and independently verifiable; nothing here touches the orchestration write
  path or the engine fold.
- **Plan query reads disk.** *Mitigation:* same-process local read of an artifact the daemon already
  round-trips on boot; acceptable and matches the deployed pattern.

## What's deferred (homed, not floating)

- **Editing** budget caps / config from the UI → **Phase 5 Settings surface + a config-write seam** (config
  remains file-sourced).
- **Bounded War Log history query** → intentionally **not** added: the War Log is the **client-folded Fleet
  stream**; the unbounded-cold-replay cost is homed to **Phase 8** alongside activity-log retention + `Seq`
  widening.
- All UI rendering of this data → **Phase 4–5**.
