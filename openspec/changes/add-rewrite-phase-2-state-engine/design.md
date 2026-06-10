## Context

Phase 2 of the Orc greenfield rewrite — the **state engine + domain persistence**. Authoritative scope:
`v2-specs/_planning/orc-rewrite-high-level-plan.md` §10 Phase 2, §5.3 (state & data), §6 (domain model),
§1.1 (direct cutover). It implements ADR-001 (CQRS-lite, not full event sourcing), ADR-002 (work-items in
SQLite, Dolt dropped), ADR-003 (conditions as data-driven descriptors — *already deployed*), ADR-005
(phases as data — *already deployed*), ADR-011 (per-topic monotonic sequence = resume cursor + projection
versioning).

**What is already deployed (Phase 0/1) — persist it, do not re-model it:**
- `protocol/src/domain/condition.rs` — the 9 `ConditionKind`s + `ConditionDescriptor` (needs_you,
  `AutoResolveTrigger`, KIND label, `Routing{Inbox,Ambient}`) + `Condition{id,kind,on,detail}`.
- `entity.rs` — `Entity{Workspace,Project,Goal,Bead}` (+ `AutonomyPosture`); Goal carries `branch` + `phase`.
- `state_matrix.rs`/`run_state.rs`/`status.rs`/`phase.rs`/`supervised_worker.rs` — run-state×status,
  phases-as-data, the parametric protocol.
- `daemon/store/src/lib.rs` — minimal: `schema_migrations`, `topic_cursor` (resume cursor), `write_intent`
  (Phase-1 journal); WAL + `synchronous=NORMAL` + `foreign_keys=ON`; `SCHEMA_VERSION = 1`. Its own doc:
  "the full write model lands in Phase 2."
- `daemon/engine/src/fold.rs` — the pure fold (`FleetState` + Phase-1 `HealthPolicy`), zero I/O.

## Goals / Non-Goals

- **Goals:** the CQRS-lite write model + activity/outbox log + read projections; authoritative columns +
  synchronous read-after-write; condition emission + the Inbox queue + auto-resolve; the git branch
  topology + serialized ff-merge + conflict detection; SQLite work-tracking + the dep-graph `ready` query;
  the data spine + SQLite operational envelope.
- **Non-Goals (Phase 3+):** the orchestration *logic* (lifecycle flows, the bounded review loop, approval
  gates + the safety net, the conflict-resolver *agent*, persona layering, cost); all UI incl. *rendering*
  the Inbox/War Log (Phases 4–5). Phase 2 ships data + mechanism, not policy or pixels.

## Decisions

- **CQRS-lite, not event sourcing (ADR-001).** The normalized typed **write model** is the system of
  record; an append-only **activity/outbox table** captures domain events (the War Log + the WS delta
  source) behind a clean **command→event seam** so full ES stays an additive future upgrade. Read models
  affecting a live-UI promise (spec §12/§26 "resolving clears the row live") are updated **synchronously in
  the same transaction** — no eventual-consistency on read-after-write. **Terminal bytes never enter the
  durable store** (they live in the Phase-1 `pipe-pane` logs); the log holds typed domain events only.
- **Authoritative columns.** The review-round counter and condition state are **columns**, never derived
  projection artifacts — the §25 safety net depends on them and must never re-/skip-escalate from
  projection lag.
- **The engine stays a pure fold; the store is downstream.** Effects flow `command → engine.fold →
  (events) → store`. The store is **driven by** the engine's emitted events; the engine never reads the
  store mid-fold (it folds over events). Projections are pure folds the store materializes.
- **Conditions reuse the deployed descriptor table.** Emission/resolution/Inbox-routing derive generically
  from `ConditionKind::descriptor()` (no per-condition branching); resolution binds to the typed
  `AutoResolveTrigger`. `RESOLVED` is a log entry, never a row/filter.
- **Work-tracking in SQLite (ADR-002).** Beads/Dolt dropped; work-items are SQLite rows behind a
  `WorkTracking` trait (dep DAG + `ready`), the shipped default — no cross-store mirror (which would
  reintroduce the staleness the rewrite exists to kill).
- **Git topology against real git.** A goal branch off main; bead branches off the goal branch with
  per-bead worktrees; approved beads **ff-merge serialized**; divergence rebases; a true conflict is
  **detected** and surfaced (resolved by the Phase-3 agent). Never merge to main unasked.
- **Data spine.** ULID/UUIDv7 ids; **one monotonic per-topic sequence** (extends the deployed
  `topic_cursor`) that is the WS resume cursor; an **injected `Clock`** (virtualized in tests); **command
  idempotency keys**; multi-project isolation = **one SQLite file + `project_id` FK** (not file-per-project).
  Migration tooling versions write + read schemas; boot integrity-check; backup cadence.
- **The transactional command seam (audit-hardened).** Each command runs in **one SQLite transaction** —
  durable idempotency check/write → write-model mutation → `activity_log` append → live-promise projection
  update → commit, then broadcast **after** commit. The walking-skeleton **in-memory `TopicLog` +
  `IdempotencyRegistry` are removed** (direct cutover); the durable `activity_log` is the source of
  sequence and history. This is what makes "synchronous read-after-write" and "committed idempotency" real.
- **A single total order.** The activity log carries a per-project monotonic `log_seq` across all topics;
  per-`(project_id, topic)` sequences derive from it and are the durable resume cursors. Every projection
  folds in that total order, so cross-topic projections (the Inbox) are well-defined and "rebuild ==
  incremental" is falsifiable. The persisted sequence is a **64-bit** integer (no `u32` wrap on the
  unbounded log).
- **The condition resolution key.** An open condition stores `(auto_resolve_on, on)`; a resolve event names
  that key and resolves exactly the matching open condition(s) — never the wrong one, none, or too many.
  The `AutoResolveTrigger`s gain **appendable resolve events** (they were descriptor metadata only).
- **Git ↔ SQLite consistency.** A ff-merge is two-phase reconcilable (record `merging` → git op → record
  `merged` by sha; boot reconcile by sha), mirroring the Phase-1 write-intent journal — the two non-atomic
  systems can never silently diverge.
- **`Clock` placement.** The pure engine fold keeps receiving time as `now_ms` **data** (it gains no
  `Clock`); only the effectful store uses an injected `Clock` for its own timestamps.

## Decisions (resolved — board-advocated)

- **(a) Phase-2/Phase-3 boundary — RESOLVED.** Phase 2 owns the **emit/resolve/project machinery**, the
  **authoritative columns** (review-round counter, condition state), the git-topology **mechanics**,
  **work-tracking**, and the **mechanical** mappings (liveness `AwaitingInput{Question}` → `QUESTION`;
  `EngineCommand::Capacity` → `Capacity`). Phase 3 owns the **policy** that *decides* when to emit the
  policy-driven conditions (PLAN_REVIEW, GOAL_REVIEW, ESCALATION at max-rounds, DELIVERY, and `BLOCKED`
  from a work signal) and when to rebase/ff-merge — by *calling* Phase-2 APIs. The specs are drawn to
  this line.
- **(b) Inbox projection — RESOLVED.** The Inbox **queue projection + its served query** land fully in
  Phase 2 (data + auto-clear + read≠resolved); Phase 4 only **renders**.
- **(c) Run→entity binding — RESOLVED (extend the spawn path).** The launch/`AgentSpawned` path carries
  the `EntityRef` the run inhabits, and the binding is persisted **atomically at spawn** — no separate
  `BindRun`, so a run is never in an unbound intermediate state (aligns with the zero-problematic-state
  invariant).
- **(d) Capacity condition — RESOLVED (Phase 2, mechanical).** The deployed `EngineCommand::Capacity`
  effect maps mechanically to a `Capacity` condition, exactly like liveness→QUESTION; it lands in Phase 2.
  Only *policy-driven* conditions are Phase 3.

## Risks / Trade-offs

- **Risk:** projection drift (rebuild ≠ incremental). *Mitigation:* a property test asserting a full
  rebuild equals the incrementally-folded state for every projection; projection versioning forces rebuild
  on shape change.
- **Risk:** condition emit↔resolve races (a row clears twice / never). *Mitigation:* the typed
  `AutoResolveTrigger` binding + an idempotent resolve keyed on the condition id, all in one transaction.
- **Risk:** ff-merge interleaving corrupts the goal branch. *Mitigation:* a serialized merge queue per goal
  branch; tested against real git with concurrent approved beads.
- **Risk:** schema migration of an existing on-disk DB. *Accepted/greenfield:* there is no production data
  yet; the migration tool is built now so later phases append cleanly. Tested by migrating a v1 DB → v2.

## Migration Plan

Direct cutover, additive on Phase 0/1 — `SCHEMA_VERSION` 1 → 2 via the migration tool (idempotent, in one
transaction). No v1 data to migrate (greenfield). New wire types generated via `ts-rs`; drift + round-trip
+ `never`-default gates keep both sides in sync.

## Open Questions

- (a)–(d) resolved (board-advocated) — see Decisions above; the specs/tasks reflect them.
- Activity-log retention: **resolved** — keep-all in Phase 2 (now a `state-store` requirement); a
  cap+archive policy is a deferred operational concern.
