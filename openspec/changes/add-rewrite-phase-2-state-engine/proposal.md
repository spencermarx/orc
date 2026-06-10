# Change: State engine + domain persistence (Phase 2)

## Why

Phase 2 builds the **data/state layer** that the orchestration logic (Phase 3) will drive. The domain
**model** is already deployed (Phase 0 `domain-model` + Phase 1) — the 9 conditions as descriptors with
their `AutoResolveTrigger` binding, the Workspace→Project→Goal→Bead hierarchy, the run-state×status matrix,
phases-as-data, the parametric worker protocol. Phase 2 **persists and projects** that model: it turns the
minimal Phase-0 store (a resume cursor + the Phase-1 write-intent journal) into the real **CQRS-lite state
engine** — a normalized SQLite write model + an append-only activity/outbox log + read projections — adds
**condition emission + the Inbox queue**, the **git branch topology**, **SQLite-backed work-tracking**
(Beads/Dolt dropped), and the **data spine** (ids, the monotonic resume sequence, an injected clock,
command idempotency, multi-project isolation) the whole system depends on.

## What Changes

Six new capabilities (all **ADDED** — they persist/extend the deployed model; no deployed spec changes
behavior):

- **ADD `state-store`** — the CQRS-lite **write model** (system of record) + an **append-only
  activity/outbox log** (the War Log + WS delta source; a single per-project total order; retained in
  full); **authoritative columns** for correctness-critical state (review-round counter on a `bead_review`
  row, condition state); **synchronous read-after-write** for live-promise read models; terminal bytes
  stay out of the durable store; the **data spine** (ULID/UUIDv7 ids, a per-`(project,topic)` **64-bit**
  monotonic sequence = the durable resume cursor, an injected `Clock`, multi-project `project_id`
  isolation) and the SQLite operational envelope (WAL, **versioned-step migrations** + boot order,
  integrity-check fail-fast, backup).
- **ADD `command-seam`** — the **entity-lifecycle commands + events** that populate the write model; the
  **single-transaction command seam** (durable idempotency → write-model → activity-log append →
  live-promise projection → commit → broadcast), **retiring the walking-skeleton in-memory `TopicLog` +
  `IdempotencyRegistry`** (direct cutover); **durable command idempotency** (survives restart); the
  persisted **run→entity binding**.
- **ADD `read-projections`** — read models are a deterministic **fold over the activity log**; a full
  rebuild **equals** the incrementally-folded state; projections carry a **version** that triggers rebuild.
- **ADD `condition-lifecycle`** — condition **emission + persistence + auto-resolve** keyed on a
  **resolution key** `(AutoResolveTrigger, EntityRef)` (so a trigger resolves exactly the right open
  condition; `RESOLVED` is a log entry, the row clears) + the live, auto-clearing **Inbox queue
  projection** (read ≠ resolved); and the **emit-once** mapping of a Phase-1 `AwaitingInput{Question}`
  liveness fact into a `QUESTION` condition (`BLOCKED` is emitted by Phase-3 orchestration).
- **ADD `git-topology`** — against **real git**: a goal branch off main, bead branches off the goal branch
  with per-bead worktrees, **serialized fast-forward merge** of approved beads, divergence rebase, and
  conflict **detection** (the conflict-resolver *agent* is Phase 3). Never merges to main unasked.
- **ADD `work-tracking`** — work-items (beads) persisted in **SQLite behind a `WorkTracking` trait** (Dolt
  dropped) with a dependency **DAG** and a **`ready`** query (deps done + unassigned).

## Impact

- **New capabilities (specs):** `state-store`, `command-seam`, `read-projections`, `condition-lifecycle`,
  `git-topology`, `work-tracking`.
- **Extended implementation (under existing Phase-0/1 requirements — no deployed spec MODIFIED):**
  `daemon/store` (schema → v2 via versioned-step migrations: the write model + activity/outbox log +
  projections + data-spine tables); the **command-seam retires the in-memory `TopicLog` +
  `IdempotencyRegistry`** in `daemon/api` (direct cutover); `protocol/src/domain/` (persisted `Condition`
  state + the resolution key, the new **entity-lifecycle + activity** command/event kinds, the run→entity
  binding, the review-round counter as authoritative — the existing `Entity`/`Condition`/`Phase` types are
  *persisted*, not re-modeled); the engine fold stays pure/zero-I/O (the store materializes projections);
  new `CommandKind`/`EventKind` variants (each with its companion `*Tag` + `ALL`) and the **first**
  `QueryKind`/`QueryResultKind` `*Tag`/`ALL` companions, generated to TS via the existing `ts-rs` + drift gate.
- **Decisions (resolved — board-advocated; see `design.md`):** (a) the **Phase-2/Phase-3 boundary** is
  machinery (Phase 2) vs. policy (Phase 3); (b) the **Inbox queue projection** lands fully in Phase 2,
  render in Phase 4; (c) the **run→entity binding** is carried on the spawn path and persisted
  **atomically at spawn** (no `BindRun`); (d) the mechanical **`Capacity` condition** lands in Phase 2
  alongside liveness→QUESTION.
- **Out of scope (Phase 3+):** the orchestration logic/engine flows (investigate/plan(board)/decompose/
  dispatch/setup/build/review/deliver), the bounded review loop, approval gates + the safety net, the
  conflict-resolver **agent**, persona layering, **cost/telemetry** (Phase 3); all UI surfaces incl.
  rendering the Inbox/War Log (Phases 4–5).
