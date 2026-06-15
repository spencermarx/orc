## ADDED Requirements

### Requirement: The v8 migration — UI read-projection columns and the goal outcome record
The store SHALL advance by a **contiguous `v7 → v8` versioned-step migration** (`target_version()` 7 → 8; the
`migrate` rebuild/round-trip assertions advance with it; a `migrations/CHANGELOG.md` entry) adding the durable
state the UI read-projections need:
- **`created_at`** on the `bead` and `goal` rows, **`NOT NULL` with a backfill** for existing rows from that
  entity's first `activity_log` row timestamp (its honest creation time) — following the v5 precedent that a
  NULL would be a typed hole; age must be representable for the installed base, not just new rows.
- A **`goal_outcome`** record persisted **in the delivery/abandon transaction** — the result
  (delivered/abandoned), the merged flag, the PR/merge identifier, the completion timestamp, and a
  **point-in-time `final_cost` snapshot**. `final_cost` is an explicit snapshot taken at completion (the
  goal's runs may later be reaped); a live `Cost{Goal}` query MAY diverge from it if cost is re-ingested
  post-completion — `GoalHistory` reports the snapshot.
- A nullable **`caused_by` provenance column** (a `CorrelationId`) on the `activity_log` row, written for
  events the api cascade roots in a command (threaded through the imperative-shell post-commit re-feed under
  the connection lock — **never** through the pure fold, and **never** inside the `EventKind` JSON, so it is
  inert to replay and rebuild-equals-incremental holds). It is War-Log provenance, not a UI reconciliation
  contract. Events not rooted in a command (autonomous, liveness-driven) carry NULL.
- A **`cause` column on the `inbox` projection** (the deployed projection drops `Condition.cause`), with an
  **`INBOX_VERSION` bump** so the projection rebuilds from the log — `cause` is present on the
  `ConditionEmitted` events, so the rebuild reproduces it and rebuild-equals-incremental holds.

All additions are nullable-or-backfilled (or projection-rebuilt); there is **no write-model data rewrite**.
Direct cutover: the round-erased `DomainStatusKind` projection and the `tracing`-only budget-alert path are
deleted in this change, not dual-kept.

#### Scenario: A goal completion records its outcome snapshot
- **WHEN** a goal is delivered (merged) or abandoned
- **THEN** a `goal_outcome` row records the result, PR/merge id, timestamp, and the `final_cost` snapshot in
  the same transaction, and `GoalHistory{project}` returns it

#### Scenario: A command's effects carry a provenance correlation; autonomous ones do not
- **WHEN** a command roots a cascade that appends several events (the direct effect plus the api re-feed)
- **THEN** each such `activity_log` row carries the same `caused_by` `CorrelationId`, the broadcast `Delta`s
  echo it for the War Log, and a later autonomous/liveness event carries `caused_by = NULL` — with `caused_by`
  never appearing inside the `EventKind` payload (so replay/rebuild are unaffected)

#### Scenario: The inbox projection carries cause after a version-bumped rebuild
- **WHEN** the `inbox` projection is rebuilt under the bumped `INBOX_VERSION`
- **THEN** each row carries the originating condition's `cause` (reproduced from the `ConditionEmitted` log
  events), and the rebuild equals the incremental projection

#### Scenario: The migration is a clean contiguous step with backfill
- **WHEN** a v7 store opens under the v8 daemon
- **THEN** it migrates to v8 — adding the columns + `goal_outcome` table and backfilling `bead`/`goal`
  `created_at` from each entity's first activity-log timestamp — with no data rewrite, and `target_version()`
  is 8
