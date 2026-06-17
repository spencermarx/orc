## ADDED Requirements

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
