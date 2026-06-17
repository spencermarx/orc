# state-store Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-2-state-engine. Update Purpose after archive.
## Requirements
### Requirement: CQRS-lite write model and activity log
The store SHALL keep a normalized typed **write model** as the system of record and an **append-only
activity/outbox log** of domain events (the War Log + the WS delta source). The activity log SHALL be
append-only and, in Phase 2, **retained in full** (no compaction or deletion; a cap+archive policy is a
deferred operational concern).

#### Scenario: The write model is the system of record and the log is append-only
- **WHEN** state changes via a command
- **THEN** the write model holds the current state and the activity log gains one appended event
- **AND** existing activity-log rows are never mutated or deleted

### Requirement: Authoritative columns for correctness-critical state
The review-round counter and condition state SHALL live in **authoritative columns** on a defined owning
row — a per-bead/worker review row holding `(round, domain_status, run_state)` — never derived from a read
projection. Escalation logic (the §25 safety net) SHALL read the round counter from its column.

#### Scenario: The round counter is authoritative and survives a rebuild
- **WHEN** the review-round counter reaches its max and an escalation fires
- **THEN** the count was read from its column (not recomputed from a projection)
- **AND** rebuilding projections does not change the stored count or re-fire the escalation

### Requirement: Synchronous read-after-write for live promises
Any read model that backs a live-UI promise SHALL be updated in the **same transaction** as the write that
affects it — no eventual consistency on read-after-write.

#### Scenario: Resolving clears the row with no lag
- **WHEN** a condition is resolved
- **THEN** its Inbox row is cleared within the same transaction, so a subsequent read never sees it open

### Requirement: Terminal bytes excluded from the durable store
The durable store SHALL hold typed domain events only; agent terminal/stream bytes SHALL NOT be persisted
in it (they live in the Phase-1 `pipe-pane` logs).

#### Scenario: Streamed output is not in the store
- **WHEN** an agent streams output
- **THEN** that output is absent from the SQLite store, while the activity log holds the typed domain events

### Requirement: Activity-log ordering and the durable resume cursor
The activity log SHALL have a **single total order** per project (a monotonic `log_seq` across all topics
within a `project_id`). A **per-`(project_id, topic)` monotonic sequence** SHALL be derived from that total
order, stored as a 64-bit integer with a unique `(project_id, topic, seq)`, and **durably persisted as the
WS resume cursor** so it survives a daemon restart. A client SHALL resume from its last sequence — even
across a restart — with no gap or duplicate.

#### Scenario: Resume survives a restart with no gap or duplicate
- **WHEN** events are appended, a client records its last sequence, the daemon restarts, and the client reconnects with that sequence
- **THEN** it receives exactly the events after that sequence, in total order, with none lost or duplicated

### Requirement: The data spine
Ids SHALL be ULID or UUIDv7 (time-ordered). The store's own timestamps SHALL come from an **injected
`Clock`** (virtualized in tests); the pure engine fold continues to receive time as `now_ms` **data** (it
gains no `Clock`). Multi-project isolation SHALL be **one SQLite file with a `project_id` foreign key on
every project-scoped table and query** (not one file per project), so no query can read across projects.

#### Scenario: A query cannot leak across projects
- **WHEN** a read or write is performed for a project
- **THEN** it is scoped by `project_id` and cannot observe or mutate another project's rows

### Requirement: SQLite operational envelope
The store SHALL run WAL + `synchronous=NORMAL` (whose power-loss window — the last commit may be lost on an
OS/host crash, but the DB is never corrupted — SHALL be documented in the migrations changelog). Schema
evolution SHALL be an **ordered list of versioned migration steps** applied in order at boot (each in one
transaction, able to alter/backfill, not only `CREATE IF NOT EXISTS`), advancing the schema version.
Read-model/projection versions SHALL be tracked **separately** from the write-schema version. The boot
sequence SHALL be: **migrate write schema → integrity-check → migrate/rebuild read projections → reconcile
→ resume**. A corrupt database detected by the boot integrity-check SHALL **halt boot with a typed error**,
not proceed. A **backup** entry point SHALL produce a consistent snapshot while the daemon runs (WAL-safe).

#### Scenario: Boot migrates in order, checks integrity, and fails fast on corruption
- **WHEN** the daemon boots on a v1 database
- **THEN** it applies the pending versioned steps in order to reach v2, runs the integrity-check, then
  migrates/rebuilds read projections before reconcile and resume
- **AND** if the integrity-check finds corruption, boot halts with a typed error rather than serving

### Requirement: The v3 migration — typed project class, repo location, bead detail + identity
A **contiguous versioned-step migration (v2 → v3)** SHALL add (the prior step 2 is **not** edited;
`SCHEMA_VERSION`→3; the v2-hardcoded tests advance): on **`project`** — `repo_path`/`worktree_root`
(nullable), `default_branch TEXT NOT NULL DEFAULT 'main'`, and a **`kind` discriminant**
(`CHECK (kind IN ('system','real'))`, backfilling `proj-system` to `system`) with a table-level
**`CHECK (kind='system' OR (repo_path IS NOT NULL AND worktree_root IS NOT NULL))`** — so "a real project
has a repo" is **schema-enforced** and the system-project exemption (never orchestrated, never
git-executed) keys off a typed discriminant, not magic-id comparisons; on **`bead`** — `description`,
`acceptance_criteria`, and the provision-recorded **`branch`**/**`worktree`** (nullable until provisioned);
on **`goal`** — the involve-override carriers. The command seam SHALL build the `*Created` events,
write-model rows, and projections with the new fields.

#### Scenario: The v3 migration lands typed and constraint-checked
- **WHEN** the daemon boots against an on-disk v2 schema
- **THEN** the v3 step adds the columns + the `kind` discriminant + the CHECK (the `proj-system` row backfilled
  to `kind='system'`), advances `schema_migrations` to 3 under the deployed boot order, idempotently
- **AND** inserting a `real` project without a repo location violates the CHECK (illegal state
  unrepresentable at the schema), and the `SCHEMA_VERSION`-dependent tests assert v3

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

### Requirement: The v9 migration — the goal planning seed

The store SHALL advance by a **contiguous `v8 → v9` versioned-step migration** (`target_version()` 8 → 9;
the prior steps are **not** edited; the `SCHEMA_VERSION`-dependent tests advance; a `migrations/CHANGELOG.md`
entry) adding a nullable **`planning_seed TEXT`** column on the **`goal`** row — the board's planning input,
distinct from `name`. The addition is **nullable, no write-model rewrite** (existing goals have a `NULL`
seed = the valid Draft state). The command seam SHALL write `planning_seed` from `CreateGoal` and build the
`GoalCreated` event carrying it.

#### Scenario: The v9 migration lands the planning-seed column

- **WHEN** the daemon boots against an on-disk v8 schema
- **THEN** the v9 step adds the nullable `goal.planning_seed` column, advances `schema_migrations` to 9 under
  the deployed boot order idempotently, with no data rewrite — and `target_version()` is 9

### Requirement: Recent-activity bounded cold read over the activity log

The store SHALL provide a bounded cold read of the War-Log — `recent_activity(project, limit)` — returning
the **most-recent `Fleet`-topic rows** of the `activity_log` for the project (`WHERE project_id = ?1 AND
topic = 'fleet' ORDER BY seq DESC LIMIT ?2`), reversed to **oldest→newest** for fold order, each row
carrying its per-`(project, Fleet)` **`seq`**, decoded `event`, and `caused_by` provenance — so it folds
through the same War-Log reducer as the live `Fleet` deltas and dedups against the live subscription by
`(topic, seq)`. It SHALL read the existing `activity_log` (**no migration**: every column it needs is
already present) and SHALL NOT read terminal/stream bytes (those are never in the store).

#### Scenario: The cold read returns a bounded recent Fleet tail with live-aligned seqs

- **WHEN** N `Fleet` events have been appended for a project and `recent_activity(project, K)` is called
- **THEN** it returns the last `K` rows oldest→newest, each carrying the `seq` the live `Delta`/`read_since`
  would carry (not `log_seq`) and its `caused_by`, filtered to the `Fleet` topic — so a gateway folding them
  through the War-Log reducer then continuing on the live subscription sees no duplicate and no gap

