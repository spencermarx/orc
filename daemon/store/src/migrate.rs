//! The **versioned-step migration runner** (the ops envelope).
//!
//! Schema evolution is an **ordered list of steps**, each applied in **one transaction**, each able to
//! `ALTER`/backfill (not only `CREATE IF NOT EXISTS`), advancing `schema_migrations`. This replaces the
//! Phase-0 single-batch `migrate()` (which could not alter or backfill). The runner is idempotent: only
//! steps newer than the recorded version run, so booting a v1 database applies exactly the pending
//! steps to reach v2.
//!
//! Read-model/**projection** versions are tracked **separately** (in `projection_version`), so a
//! projection-shape change rebuilds without bumping the write-schema version (see [`crate::projection`]).

use rusqlite::Connection;

/// The reserved system workspace/project that anchors fleet-level + un-orchestrated activity (e.g. the
/// Phase-1 agent runs that predate orchestrated projects). Real projects are created via `CreateProject`.
pub const SYSTEM_WORKSPACE_ID: &str = "ws-system";
pub const SYSTEM_PROJECT_ID: &str = "proj-system";

/// One ordered migration step.
struct Step {
    version: i64,
    name: &'static str,
    up: fn(&Connection) -> rusqlite::Result<()>,
}

/// Every migration step, in order. The last `version` is the current [`crate::SCHEMA_VERSION`].
const STEPS: &[Step] = &[
    Step {
        version: 1,
        name: "phase-0/1 baseline",
        up: step_1_baseline,
    },
    Step {
        version: 2,
        name: "phase-2 state engine",
        up: step_2_state_engine,
    },
    Step {
        version: 3,
        name: "live-execution model (typed project class, repo location, bead detail + identity)",
        up: step_3_live_execution_model,
    },
    Step {
        version: 4,
        name: "domain-signal channel (the round bound at reviewer spawn + one verdict per run)",
        up: step_4_domain_signal_channel,
    },
    Step {
        version: 5,
        name: "goal-review gate (the durable goal-review round + the withheld-gate record)",
        up: step_5_goal_review_gate,
    },
    Step {
        version: 6,
        name: "restart continuity (the run_binding.role for fleet-reconcile posture rebuild)",
        up: step_6_run_binding_role,
    },
    Step {
        version: 7,
        name: "cost bounded context (persisted per-turn cost + the typed condition.cause)",
        up: step_7_cost_and_cause,
    },
    Step {
        version: 8,
        name: "UI read-projections (created_at backfill + goal_outcome + caused_by + inbox.cause)",
        up: step_8_ui_read_projections,
    },
    Step {
        version: 9,
        name: "co-planning seed (the goal's planning input, distinct from its display name)",
        up: step_9_goal_planning_seed,
    },
];

/// Apply every pending step in order, each in its own transaction. Returns the version reached.
///
/// Foreign-key enforcement is disabled for the migration window (a `PRAGMA` is a no-op inside a
/// transaction, so it must bracket the step transactions): a step may use the standard SQLite
/// **table-rebuild** pattern (create-new → copy → drop-old → rename) to add table-level CHECKs,
/// which would otherwise trip FK enforcement on the drop/rename. With FKs off, a rename does NOT
/// rewrite children's `REFERENCES` clauses — they keep naming the (rebuilt) table. A
/// `foreign_key_check` afterwards proves no orphaned reference was introduced before enforcement
/// is restored.
pub fn run(conn: &mut Connection) -> rusqlite::Result<i64> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY);",
    )?;
    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?;
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    for (expected, step) in (1i64..).zip(STEPS.iter()) {
        // Steps are a contiguous 1.. sequence; a gap/dupe is a programming error caught in tests.
        debug_assert_eq!(
            step.version, expected,
            "migration step '{}' is out of order (expected v{expected})",
            step.name
        );
        if step.version > current {
            let tx = conn.transaction()?;
            (step.up)(&tx)?;
            tx.execute(
                "INSERT INTO schema_migrations (version) VALUES (?1)",
                [step.version],
            )?;
            tx.commit()?;
        }
    }
    let violations: i64 =
        conn.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    if violations > 0 {
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT),
            Some(format!(
                "migration left {violations} orphaned foreign-key reference(s)"
            )),
        ));
    }
    Ok(STEPS.last().map(|s| s.version).unwrap_or(0))
}

/// The highest version any step would reach (the target [`crate::SCHEMA_VERSION`]).
pub const fn target_version() -> i64 {
    // `STEPS` is non-empty by construction; index its last entry.
    STEPS[STEPS.len() - 1].version
}

/// Step 1 — the Phase-0/1 baseline: the resume-cursor + the write-intent journal. Recreating it on a
/// fresh DB yields exactly the on-disk shape an existing v1 database already has.
fn step_1_baseline(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS topic_cursor (
             topic TEXT PRIMARY KEY,
             seq   INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS write_intent (
             id    TEXT PRIMARY KEY,
             run   TEXT NOT NULL,
             pane  TEXT NOT NULL,
             text  TEXT NOT NULL,
             consumed INTEGER NOT NULL DEFAULT 0
         );",
    )
}

/// Step 2 — the Phase-2 state engine: the CQRS-lite write model, the append-only activity/outbox log
/// (a per-project total order + per-(project,topic) 64-bit seq), durable idempotency, the run→entity
/// binding, the reconcilable merge journal, projection-version tracking, and the system project that
/// anchors fleet-level activity. `topic_cursor` is rebuilt project-scoped (alter + backfill).
fn step_2_state_engine(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "-- ── Entity hierarchy (write model; system of record) ───────────────────────────────────
         CREATE TABLE workspace (
             id   TEXT PRIMARY KEY,
             name TEXT NOT NULL
         );
         CREATE TABLE project (
             id        TEXT PRIMARY KEY,
             workspace TEXT NOT NULL REFERENCES workspace(id),
             name      TEXT NOT NULL,
             autonomy  TEXT NOT NULL              -- AutonomyPosture: 'Yolo' | 'Interactive'
         );
         CREATE TABLE goal (
             id         TEXT PRIMARY KEY,
             project_id TEXT NOT NULL REFERENCES project(id),
             name       TEXT NOT NULL,
             branch     TEXT NOT NULL,
             phase      TEXT NOT NULL             -- LifecyclePhase
         );
         CREATE TABLE bead (
             id         TEXT PRIMARY KEY,
             project_id TEXT NOT NULL REFERENCES project(id),
             goal_id    TEXT NOT NULL REFERENCES goal(id),
             title      TEXT NOT NULL,
             status     TEXT NOT NULL,            -- DomainStatusKind label
             assignee   TEXT,                     -- nullable run id (the run working it)
             merged_sha TEXT                      -- nullable; set when its branch ff-merges (the 'done' half)
         );
         CREATE TABLE bead_dependency (
             project_id TEXT NOT NULL REFERENCES project(id),
             bead_id    TEXT NOT NULL REFERENCES bead(id),   -- the dependent
             depends_on TEXT NOT NULL REFERENCES bead(id),   -- the prerequisite
             PRIMARY KEY (bead_id, depends_on)
         );
         -- The authoritative review-round counter (never a projection artifact).
         CREATE TABLE bead_review (
             bead_id       TEXT PRIMARY KEY REFERENCES bead(id),
             project_id    TEXT NOT NULL REFERENCES project(id),
             round         INTEGER NOT NULL DEFAULT 0,
             domain_status TEXT NOT NULL,         -- DomainStatusKind label
             run_state     TEXT NOT NULL          -- RunState label
         );
         -- Open conditions (authoritative). RESOLVED is a log entry, never a 10th kind; a resolved row
         -- keeps state='resolved'+resolved_seq for history, and the live Inbox projection clears it.
         CREATE TABLE condition (
             id              TEXT PRIMARY KEY,
             project_id      TEXT NOT NULL REFERENCES project(id),
             kind            TEXT NOT NULL,        -- ConditionKind
             on_kind         TEXT NOT NULL,        -- EntityRef tag: Workspace|Project|Goal|Bead
             on_id           TEXT NOT NULL,        -- EntityRef id (the resolution-key entity)
             detail          TEXT,                 -- nullable
             auto_resolve_on TEXT NOT NULL,        -- AutoResolveTrigger (resolution-key trigger)
             state           TEXT NOT NULL,        -- 'open' | 'resolved'
             resolved_seq    INTEGER,              -- nullable; the total-order log_seq of the RESOLVED entry
             emitted_seq     INTEGER NOT NULL      -- the total-order log_seq of the emit (stable ordering)
         );
         CREATE INDEX condition_resolution_key
             ON condition (project_id, auto_resolve_on, on_kind, on_id, state);

         -- ── Append-only activity/outbox log (the War Log + WS delta source) ───────────────────────
         -- A single per-project total order (log_seq) across all topics; a per-(project,topic) 64-bit
         -- seq derives from it and is the durable resume cursor. Retained in full (no compaction).
         CREATE TABLE activity_log (
             project_id TEXT NOT NULL REFERENCES project(id),
             log_seq    INTEGER NOT NULL,          -- per-project total order (i64; unbounded)
             topic      TEXT NOT NULL,             -- the wire topic key (e.g. 'fleet', 'agent:<run>')
             seq        INTEGER NOT NULL,          -- per-(project,topic) sequence (i64)
             event      TEXT NOT NULL,             -- serialized EventKind (typed domain event; no terminal bytes)
             ts         INTEGER NOT NULL,          -- store Clock ms
             PRIMARY KEY (project_id, log_seq),
             UNIQUE (project_id, topic, seq)
         );

         -- Durable resume cursor: the head per-(project,topic), persisted synchronously on append so a
         -- client resumes after a restart with no gap/dup. (Rebuilt project-scoped from the v1 table.)
         ALTER TABLE topic_cursor RENAME TO topic_cursor_v1;
         CREATE TABLE topic_cursor (
             project_id TEXT NOT NULL,
             topic      TEXT NOT NULL,
             seq        INTEGER NOT NULL,
             PRIMARY KEY (project_id, topic)
         );
         INSERT INTO topic_cursor (project_id, topic, seq)
             SELECT 'proj-system', topic, seq FROM topic_cursor_v1;
         DROP TABLE topic_cursor_v1;

         -- Durable command idempotency (committed, survives restart; full retention in Phase 2).
         CREATE TABLE idempotency (
             idempotency_key TEXT PRIMARY KEY,
             command_outcome TEXT NOT NULL,        -- serialized CommandOutcome
             applied_at      INTEGER NOT NULL
         );

         -- The run→entity binding, persisted atomically at spawn (no unbound window).
         CREATE TABLE run_binding (
             run         TEXT PRIMARY KEY,
             project_id  TEXT NOT NULL REFERENCES project(id),
             entity_kind TEXT NOT NULL,            -- EntityRef tag
             entity_id   TEXT NOT NULL
         );

         -- The reconcilable cross-system merge journal (git + SQLite are two non-atomic systems).
         CREATE TABLE merge_intent (
             id           TEXT PRIMARY KEY,
             project_id   TEXT NOT NULL REFERENCES project(id),
             bead_id      TEXT NOT NULL REFERENCES bead(id),
             goal_branch  TEXT NOT NULL,
             bead_branch  TEXT NOT NULL,
             expected_sha TEXT NOT NULL,           -- the goal-branch tip the ff-merge will produce
             state        TEXT NOT NULL,           -- 'merging' | 'merged'
             created_at   INTEGER NOT NULL
         );

         -- Projection (read-model) versions, tracked separately from the write-schema version.
         CREATE TABLE projection_version (
             name    TEXT PRIMARY KEY,
             version INTEGER NOT NULL
         );

         -- The live Inbox queue projection (Routing::Inbox open conditions); cleared synchronously on
         -- resolve (a fold over the total order; rebuildable — see crate::projection).
         CREATE TABLE inbox (
             condition_id TEXT PRIMARY KEY,
             project_id   TEXT NOT NULL,
             kind         TEXT NOT NULL,
             on_kind      TEXT NOT NULL,
             on_id        TEXT NOT NULL,
             detail       TEXT,
             needs_you    INTEGER NOT NULL,        -- 1 if it counts toward 'Needs you'
             emitted_seq  INTEGER NOT NULL
         );",
    )?;
    // Seed the system workspace + project that anchors fleet-level activity.
    conn.execute(
        "INSERT INTO workspace (id, name) VALUES (?1, 'system')",
        [SYSTEM_WORKSPACE_ID],
    )?;
    conn.execute(
        "INSERT INTO project (id, workspace, name, autonomy) VALUES (?1, ?2, 'system', 'Interactive')",
        [SYSTEM_PROJECT_ID, SYSTEM_WORKSPACE_ID],
    )?;
    Ok(())
}

/// Step 3 — the live-execution model: the **typed project class** (`kind ∈ {system, real}`) + the
/// repository location (`repo_path`/`worktree_root` nullable, `default_branch` defaulted `main`)
/// with the table-level CHECK "a real project has a repo" — added via the standard SQLite
/// **table-rebuild** (a CHECK cannot be `ALTER`ed in), the seeded `proj-system` row backfilled
/// `system` in the same step; the bead **work detail** (`description`/`acceptance_criteria`) and
/// the **provision-recorded** identity (`branch`/`worktree`, NULL = not-yet-provisioned — a typed
/// state making merge-before-provision unrepresentable); the goal **involve-override** carriers.
fn step_3_live_execution_model(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE project_v3 (
             id             TEXT PRIMARY KEY,
             workspace      TEXT NOT NULL REFERENCES workspace(id),
             name           TEXT NOT NULL,
             autonomy       TEXT NOT NULL,             -- AutonomyPosture: 'Yolo' | 'Interactive'
             kind           TEXT NOT NULL CHECK (kind IN ('system','real')),
             repo_path      TEXT,                      -- nullable: the system project has no repo
             worktree_root  TEXT,                      -- nullable: the system project has no repo
             default_branch TEXT NOT NULL DEFAULT 'main',
             CHECK (kind = 'system' OR (repo_path IS NOT NULL AND worktree_root IS NOT NULL))
         );",
    )?;
    // Copy + backfill: the reserved system row is typed 'system'; anything else is 'real' (a
    // pre-v3 real row without a repo would violate the CHECK loudly — repo paths are never invented).
    conn.execute(
        "INSERT INTO project_v3 (id, workspace, name, autonomy, kind)
             SELECT id, workspace, name, autonomy,
                    CASE WHEN id = ?1 THEN 'system' ELSE 'real' END
             FROM project",
        [SYSTEM_PROJECT_ID],
    )?;
    conn.execute_batch(
        "DROP TABLE project;
         ALTER TABLE project_v3 RENAME TO project;

         -- Bead work detail + the provision-recorded identity (NULL until provisioned).
         ALTER TABLE bead ADD COLUMN description TEXT NOT NULL DEFAULT '';
         ALTER TABLE bead ADD COLUMN acceptance_criteria TEXT NOT NULL DEFAULT '';
         ALTER TABLE bead ADD COLUMN branch TEXT;
         ALTER TABLE bead ADD COLUMN worktree TEXT;

         -- Per-goal involve-override carriers (NULL = the project config default applies).
         ALTER TABLE goal ADD COLUMN involve_plan TEXT;
         ALTER TABLE goal ADD COLUMN involve_goal_review TEXT;
         ALTER TABLE goal ADD COLUMN involve_delivery TEXT;",
    )?;
    Ok(())
}

/// Step 4 — the domain-signal channel's review safety rails on `run_binding`: the **round bound at
/// reviewer spawn** (`bound_round`, NULL for non-review runs — the `Reviewed` producer joins
/// run → bound round, never the agent echoing one) and the **one-verdict-per-run** claim
/// (`verdict_produced`, a durable uniqueness guarantee that makes transcript re-reads across a
/// restart idempotent by construction).
fn step_4_domain_signal_channel(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "ALTER TABLE run_binding ADD COLUMN bound_round INTEGER;
         ALTER TABLE run_binding ADD COLUMN verdict_produced INTEGER NOT NULL DEFAULT 0;",
    )
}

/// Step 5 — the goal-review gate (M2): the **durable goal-review round** (`goal_review.round`, the
/// goal-tier analog of `bead_review.round` — incremented on the non-Review → Review transition, the
/// round a goal reviewer's verdict is bound to) and the **withheld-gate record** (the durable analog
/// of the `condition` table; `add-restart-and-resume-continuity` rebuilds the in-flight gates from
/// it). The two in-memory gate booleans (`awaiting_merge_approval`, `delivery_pending`) are gone —
/// the gate is data now. **At most one withheld gate per entity** is enforced by the primary key.
/// Existing goals backfill a round-0 review row in the same step (NULL would be a typed hole).
fn step_5_goal_review_gate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "-- The authoritative goal-review round counter (mirrors bead_review; never a projection).
         CREATE TABLE goal_review (
             goal_id    TEXT PRIMARY KEY REFERENCES goal(id),
             project_id TEXT NOT NULL REFERENCES project(id),
             round      INTEGER NOT NULL DEFAULT 0
         );
         -- Backfill a round-0 review row for every existing goal (born with the goal hereafter).
         INSERT INTO goal_review (goal_id, project_id, round)
             SELECT id, project_id, 0 FROM goal;

         -- Withheld gates (authoritative; the durable analog of `condition`). The primary key makes
         -- 'at most one withheld gate per entity' a schema invariant, not a prose rule.
         CREATE TABLE withheld_gate (
             project_id  TEXT NOT NULL REFERENCES project(id),
             gate_kind   TEXT NOT NULL,         -- GateKind
             on_kind     TEXT NOT NULL,         -- EntityRef tag
             on_id       TEXT NOT NULL,         -- EntityRef id
             emitted_seq INTEGER NOT NULL,      -- the total-order log_seq of the withhold (stable ordering)
             PRIMARY KEY (project_id, on_kind, on_id)
         );",
    )
}

/// Step 6 — restart continuity: the **`run_binding.role`** (`AgentRole`, nullable for pre-v6
/// bindings whose role lived only in pane metadata + logged events) and the **durable per-run
/// domain-signal consumption cursor**. `add-restart-and-resume-continuity`'s fleet reconcile reads
/// the role to restore a live run's in-flight posture (engineer → dispatched/assigned,
/// conflict-resolver → resolving, reviewer → mid-review, captain → the goal's delivery recipient) —
/// so a second worker is never launched onto work a live worker inhabits (the fold ignores
/// `AgentSpawned`; the role was previously unrecoverable from the write model). The signal cursor
/// records how many of a run's ordered transcript markers the supervisor has already folded, so a
/// **transcript re-read across a restart re-folds nothing** (a worker `NeedsReview` would otherwise
/// re-enter review + re-launch a reviewer; the one-verdict-per-run claim only covered verdicts).
fn step_6_run_binding_role(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "ALTER TABLE run_binding ADD COLUMN role TEXT;
         CREATE TABLE run_signal_cursor (
             run      TEXT PRIMARY KEY,
             consumed INTEGER NOT NULL DEFAULT 0  -- markers of this run's stream already folded
         );",
    )
}

/// Step 7 — the **cost bounded context** (3c) + the **typed condition cause**.
///
/// `cost_turn` is the persisted, restart-idempotent leaf: one row per (run, turn) carrying the honest
/// availability union (cost/tokens are NULL iff `Unavailable` — never a fabricated `$0`). The
/// **PRIMARY KEY (run, turn_index)** is the idempotency backstop — re-reading a transcript after a
/// restart re-ingests the same turns, which `INSERT OR IGNORE` absorbs, so the Run→Bead→Goal→Project→
/// Workspace rollups (summed up the entity FK chain) never double-count. `at_ms` stamps the observation
/// for monthly-window budget accounting (clock-as-data). `condition.cause` (nullable `ConditionCause`)
/// adds the typed reason an escalation was raised (M2 left it a detail string).
fn step_7_cost_and_cause(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "ALTER TABLE condition ADD COLUMN cause TEXT;  -- nullable ConditionCause (3c)
         CREATE TABLE cost_turn (
             run          TEXT NOT NULL,
             turn_index   INTEGER NOT NULL,
             availability TEXT NOT NULL,   -- Known | Estimated | Unavailable (the honest union)
             cost_usd     REAL,            -- NULL iff availability = Unavailable (never $0)
             tokens       INTEGER,         -- NULL iff availability = Unavailable
             at_ms        INTEGER NOT NULL,-- observation time (clock-as-data) for monthly windowing
             PRIMARY KEY (run, turn_index) -- the per-turn idempotency backstop
         );
         CREATE INDEX cost_turn_by_run ON cost_turn (run);",
    )
}

/// Step 8 — the **UI read-projection surface** (`add-ui-read-projections`).
///
/// Adds the durable state the UI read-projections need, with no write-model data rewrite:
/// - **`created_at`** on `bead` + `goal` — `NOT NULL`, **backfilled** for existing rows from each
///   entity's first `activity_log` row timestamp (its honest creation time; the `BeadCreated`/
///   `GoalCreated` event names the id, and `MIN(ts)` is therefore the creation). Following the v5
///   precedent, a NULL would be a typed hole; new rows are stamped at creation by the write path. The
///   `ALTER … NOT NULL DEFAULT 0` is the SQLite mechanism for a non-empty table; the backfill `UPDATE`
///   immediately overwrites the placeholder with the honest creation time (the system project has no
///   beads/goals, so nothing is left at the placeholder in practice).
/// - The **`goal_outcome`** record (delivered/abandoned, merged flag, PR/merge id, completion
///   timestamp, and a **point-in-time `final_cost` snapshot** — `NULL` iff spend was `Unavailable`),
///   persisted in the delivery/abandon transaction and read by `GoalHistory{project}`.
/// - A nullable **`caused_by` `CorrelationId`** column on `activity_log` — War-Log provenance written
///   by the imperative-shell command cascade (never the pure fold, never inside the `EventKind` JSON,
///   so it is inert to replay and rebuild-equals-incremental holds). Old rows carry NULL.
/// - A **`cause` column on the `inbox` projection** — the projection rebuilds under the bumped
///   `INBOX_VERSION` (`cause` is present on the `ConditionEmitted` log events).
fn step_8_ui_read_projections(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "-- created_at on bead + goal (NOT NULL; backfilled from each entity's first activity_log ts).
         ALTER TABLE bead ADD COLUMN created_at INTEGER NOT NULL DEFAULT 0;
         ALTER TABLE goal ADD COLUMN created_at INTEGER NOT NULL DEFAULT 0;
         UPDATE bead SET created_at = COALESCE(
             (SELECT MIN(ts) FROM activity_log al
              WHERE al.project_id = bead.project_id
                AND al.event LIKE '%\"bead\":\"' || bead.id || '\"%'),
             0);
         UPDATE goal SET created_at = COALESCE(
             (SELECT MIN(ts) FROM activity_log al
              WHERE al.project_id = goal.project_id
                AND al.event LIKE '%\"goal\":\"' || goal.id || '\"%'),
             0);

         -- The goal outcome record (delivery/abandon result + point-in-time final_cost snapshot),
         -- persisted in the completion transaction and read by GoalHistory{project}.
         CREATE TABLE goal_outcome (
             goal_id    TEXT PRIMARY KEY REFERENCES goal(id),
             project_id TEXT NOT NULL REFERENCES project(id),
             result     TEXT NOT NULL,    -- GoalResult: 'Delivered' | 'Abandoned'
             merged     INTEGER NOT NULL, -- 1 iff the goal branch ff-merged
             pr_id      TEXT,             -- nullable PR / merge identifier
             final_cost REAL,             -- nullable point-in-time spend snapshot (NULL = Unavailable)
             at_ms      INTEGER NOT NULL  -- completion timestamp (store Clock ms)
         );

         -- War-Log provenance: the CorrelationId rooting a command's post-commit cascade (nullable —
         -- old rows + autonomous/liveness/agent-output events carry NULL; inert to replay).
         ALTER TABLE activity_log ADD COLUMN caused_by TEXT;

         -- The run's harness identity (which CLI) — the Roster's G20 datum, recorded at spawn from v8
         -- on and backfilled for existing bindings from each run's `AgentSpawned` activity-log event
         -- (its only prior home). NULL only for a binding whose spawn event is absent.
         ALTER TABLE run_binding ADD COLUMN harness TEXT;
         UPDATE run_binding SET harness = (
             SELECT json_extract(al.event, '$.harness') FROM activity_log al
             WHERE json_extract(al.event, '$.event') = 'AgentSpawned'
               AND json_extract(al.event, '$.run') = run_binding.run
             LIMIT 1);

         -- The inbox projection carries the condition cause (rebuilt under the bumped INBOX_VERSION).
         ALTER TABLE inbox ADD COLUMN cause TEXT;",
    )
}

/// Step 9 — the **co-planning seed**: a nullable `planning_seed TEXT` column on the `goal` row, the
/// board's planning input (the user's direction or pasted plan), **distinct from `name`** (a short
/// label). Nullable, no write-model rewrite — existing goals carry a `NULL` seed (the valid Draft
/// compose-from-scratch state). The command seam writes it from `CreateGoal`; `launch_roster` reads
/// it as the board seed (replacing the deleted `goal_name`-as-seed overload).
fn step_9_goal_planning_seed(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("ALTER TABLE goal ADD COLUMN planning_seed TEXT;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_is_nine() {
        assert_eq!(target_version(), 9);
    }

    #[test]
    fn v9_adds_the_nullable_planning_seed_column() {
        let mut conn = Connection::open_in_memory().unwrap();
        // Simulate an on-disk v8 database with an existing goal (a NULL seed = the valid Draft state).
        conn.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY);")
            .unwrap();
        step_1_baseline(&conn).unwrap();
        step_2_state_engine(&conn).unwrap();
        step_3_live_execution_model(&conn).unwrap();
        step_4_domain_signal_channel(&conn).unwrap();
        step_5_goal_review_gate(&conn).unwrap();
        step_6_run_binding_role(&conn).unwrap();
        step_7_cost_and_cause(&conn).unwrap();
        step_8_ui_read_projections(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO schema_migrations (version) VALUES (1),(2),(3),(4),(5),(6),(7),(8);
             INSERT INTO goal (id, project_id, name, branch, phase, created_at)
                 VALUES ('g1', 'proj-system', 'fix-auth', 'orc/goal/g', 'Build', 100);",
        )
        .unwrap();

        assert_eq!(run(&mut conn).unwrap(), 9);
        // The pre-v9 goal carries a NULL seed (the valid Draft state), name preserved.
        let (name, seed): (String, Option<String>) = conn
            .query_row(
                "SELECT name, planning_seed FROM goal WHERE id = 'g1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(name, "fix-auth");
        assert_eq!(
            seed, None,
            "NULL = the valid Draft compose-from-scratch state"
        );
        // A goal may carry a multi-paragraph seed distinct from its short name.
        conn.execute(
            "UPDATE goal SET planning_seed = ?1 WHERE id = 'g1'",
            ["critique this:\n\npara one\n\npara two"],
        )
        .unwrap();
        let seed: Option<String> = conn
            .query_row("SELECT planning_seed FROM goal WHERE id = 'g1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(seed.unwrap().contains("para two"));
        // Idempotent: a re-run applies nothing and stays at v9.
        assert_eq!(run(&mut conn).unwrap(), 9);
    }

    #[test]
    fn v8_backfills_created_at_and_adds_the_ui_read_projection_columns() {
        let mut conn = Connection::open_in_memory().unwrap();
        // Simulate an on-disk v7 database: steps 1..=7 applied (step 7 is NEVER edited).
        conn.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY);")
            .unwrap();
        step_1_baseline(&conn).unwrap();
        step_2_state_engine(&conn).unwrap();
        step_3_live_execution_model(&conn).unwrap();
        step_4_domain_signal_channel(&conn).unwrap();
        step_5_goal_review_gate(&conn).unwrap();
        step_6_run_binding_role(&conn).unwrap();
        step_7_cost_and_cause(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO schema_migrations (version) VALUES (1),(2),(3),(4),(5),(6),(7);",
        )
        .unwrap();
        // A v7-era goal + bead, each with a creation activity-log row (the honest creation time the
        // backfill reads). The goal is created at ts=500, the bead at ts=900.
        conn.execute(
            "INSERT INTO goal (id, project_id, name, branch, phase)
             VALUES ('g1', ?1, 'g', 'orc/goal/g', 'Build')",
            [SYSTEM_PROJECT_ID],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO bead (id, project_id, goal_id, title, status, description, acceptance_criteria)
             VALUES ('b1', ?1, 'g1', 't', 'Pending', '', '')",
            [SYSTEM_PROJECT_ID],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO activity_log (project_id, log_seq, topic, seq, event, ts)
             VALUES (?1, 1, 'fleet', 1, '{\"event\":\"GoalCreated\",\"goal\":\"g1\"}', 500)",
            [SYSTEM_PROJECT_ID],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO activity_log (project_id, log_seq, topic, seq, event, ts)
             VALUES (?1, 2, 'fleet', 2, '{\"event\":\"BeadCreated\",\"bead\":\"b1\",\"goal\":\"g1\"}', 900)",
            [SYSTEM_PROJECT_ID],
        )
        .unwrap();

        assert_eq!(run(&mut conn).unwrap(), 9);
        // created_at is backfilled from each entity's first (MIN ts) activity-log row.
        let goal_ts: i64 = conn
            .query_row("SELECT created_at FROM goal WHERE id = 'g1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(goal_ts, 500, "goal created_at = its GoalCreated ts");
        let bead_ts: i64 = conn
            .query_row("SELECT created_at FROM bead WHERE id = 'b1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(bead_ts, 900, "bead created_at = its BeadCreated ts");
        // The goal_outcome table + the caused_by / inbox.cause columns exist.
        conn.execute(
            "INSERT INTO goal_outcome (goal_id, project_id, result, merged, pr_id, final_cost, at_ms)
             VALUES ('g1', ?1, 'Delivered', 1, 'PR#412', 12.5, 1000)",
            [SYSTEM_PROJECT_ID],
        )
        .unwrap();
        for (table, col) in [("activity_log", "caused_by"), ("inbox", "cause")] {
            let has: i64 = conn
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name = '{col}'"
                    ),
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(has, 1, "{table}.{col} column exists");
        }
        // Idempotent: a re-run applies nothing and stays at v8.
        assert_eq!(run(&mut conn).unwrap(), 9);
    }

    #[test]
    fn v7_adds_the_cost_turn_leaf_and_the_typed_condition_cause() {
        let mut conn = Connection::open_in_memory().unwrap();
        assert_eq!(run(&mut conn).unwrap(), 9);
        // The cost leaf is keyed by (run, turn_index) — the per-turn idempotency backstop.
        conn.execute(
            "INSERT INTO cost_turn (run, turn_index, availability, cost_usd, tokens, at_ms)
             VALUES ('r1', 0, 'Known', 1.5, 100, 1000)",
            [],
        )
        .unwrap();
        // A duplicate turn is rejected by the PK (re-ingesting a re-read transcript never double-counts).
        let dup = conn.execute(
            "INSERT INTO cost_turn (run, turn_index, availability, cost_usd, tokens, at_ms)
             VALUES ('r1', 0, 'Estimated', 9.9, 999, 2000)",
            [],
        );
        assert!(dup.is_err(), "the per-turn PK is the idempotency backstop");
        // An Unavailable turn carries NULL cost/tokens (never a fabricated $0).
        conn.execute(
            "INSERT INTO cost_turn (run, turn_index, availability, cost_usd, tokens, at_ms)
             VALUES ('r1', 1, 'Unavailable', NULL, NULL, 1001)",
            [],
        )
        .unwrap();
        // The typed `condition.cause` column is present + nullable.
        let has_cause: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('condition') WHERE name = 'cause'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(has_cause, 1, "the condition.cause column exists");
    }

    #[test]
    fn fresh_db_migrates_straight_to_target() {
        let mut conn = Connection::open_in_memory().unwrap();
        let reached = run(&mut conn).unwrap();
        assert_eq!(reached, 9);
        let v: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(v, 9);
    }

    #[test]
    fn v3_types_the_system_project_and_enforces_real_has_repo() {
        let mut conn = Connection::open_in_memory().unwrap();
        run(&mut conn).unwrap();
        // The seeded system row was backfilled to the typed discriminant in the same step.
        let (kind, repo): (String, Option<String>) = conn
            .query_row(
                "SELECT kind, repo_path FROM project WHERE id = ?1",
                [SYSTEM_PROJECT_ID],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(kind, "system");
        assert_eq!(repo, None);
        // A 'real' project without a repo location violates the table CHECK — the illegal state is
        // unrepresentable at the schema, not prose-forbidden.
        let err = conn.execute(
            "INSERT INTO project (id, workspace, name, autonomy, kind)
             VALUES ('p-bad', ?1, 'bad', 'Yolo', 'real')",
            [SYSTEM_WORKSPACE_ID],
        );
        assert!(err.is_err(), "real ⇒ has repo must be schema-enforced");
        // An unknown kind is rejected by the discriminant CHECK.
        let err = conn.execute(
            "INSERT INTO project (id, workspace, name, autonomy, kind, repo_path, worktree_root)
             VALUES ('p-odd', ?1, 'odd', 'Yolo', 'imaginary', '/r', '/w')",
            [SYSTEM_WORKSPACE_ID],
        );
        assert!(err.is_err(), "kind is a closed discriminant");
        // A well-formed real project inserts cleanly with the defaulted base branch.
        conn.execute(
            "INSERT INTO project (id, workspace, name, autonomy, kind, repo_path, worktree_root)
             VALUES ('p-ok', ?1, 'ok', 'Yolo', 'real', '/r', '/w')",
            [SYSTEM_WORKSPACE_ID],
        )
        .unwrap();
        let branch: String = conn
            .query_row(
                "SELECT default_branch FROM project WHERE id = 'p-ok'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(branch, "main");
    }

    #[test]
    fn an_on_disk_v2_database_boots_through_db_open() {
        // The deployed boot order end to end: migrate-write → integrity-check → rebuild-read.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("orc.sqlite");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY);")
                .unwrap();
            step_1_baseline(&conn).unwrap();
            conn.execute("INSERT INTO schema_migrations (version) VALUES (1)", [])
                .unwrap();
            step_2_state_engine(&conn).unwrap();
            conn.execute("INSERT INTO schema_migrations (version) VALUES (2)", [])
                .unwrap();
        }
        let db = crate::Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), crate::SCHEMA_VERSION);
    }

    #[test]
    fn boots_an_on_disk_v2_database_to_v3_idempotently() {
        let mut conn = Connection::open_in_memory().unwrap();
        // Simulate an on-disk v2 database: steps 1+2 applied (step 2 is NEVER edited — an on-disk
        // v2 DB must take the v2→v3 path).
        conn.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY);")
            .unwrap();
        step_1_baseline(&conn).unwrap();
        conn.execute("INSERT INTO schema_migrations (version) VALUES (1)", [])
            .unwrap();
        step_2_state_engine(&conn).unwrap();
        conn.execute("INSERT INTO schema_migrations (version) VALUES (2)", [])
            .unwrap();
        // A v2-era goal + bead must survive the v3 column adds with sound defaults.
        conn.execute(
            "INSERT INTO goal (id, project_id, name, branch, phase)
             VALUES ('g1', ?1, 'g', 'orc/goal/g', 'Build')",
            [SYSTEM_PROJECT_ID],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO bead (id, project_id, goal_id, title, status, assignee, merged_sha)
             VALUES ('b1', ?1, 'g1', 't', 'Pending', NULL, NULL)",
            [SYSTEM_PROJECT_ID],
        )
        .unwrap();

        let reached = run(&mut conn).unwrap();
        assert_eq!(reached, 9);
        // The system project is typed; the v2 rows carry the new columns with sound defaults.
        let kind: String = conn
            .query_row(
                "SELECT kind FROM project WHERE id = ?1",
                [SYSTEM_PROJECT_ID],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(kind, "system");
        let (desc, branch): (String, Option<String>) = conn
            .query_row(
                "SELECT description, branch FROM bead WHERE id = 'b1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(desc, "");
        assert_eq!(branch, None, "NULL = not-yet-provisioned");
        let involve: Option<String> = conn
            .query_row("SELECT involve_plan FROM goal WHERE id = 'g1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(involve, None, "NULL = the project config default");
        // Idempotent: a re-run applies nothing and stays at v3.
        assert_eq!(run(&mut conn).unwrap(), 9);
    }

    #[test]
    fn v4_adds_the_review_rails_to_existing_bindings_with_sound_defaults() {
        let mut conn = Connection::open_in_memory().unwrap();
        // Simulate an on-disk v3 database with a live run binding.
        conn.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY);")
            .unwrap();
        step_1_baseline(&conn).unwrap();
        step_2_state_engine(&conn).unwrap();
        step_3_live_execution_model(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO schema_migrations (version) VALUES (1),(2),(3);
             INSERT INTO run_binding (run, project_id, entity_kind, entity_id)
                 VALUES ('r1', 'proj-system', 'Project', 'proj-system');",
        )
        .unwrap();

        assert_eq!(run(&mut conn).unwrap(), 9);
        // The pre-v4 binding carries the new rails with sound defaults: no bound round (not a
        // review run), no verdict produced.
        let (bound, produced): (Option<i64>, i64) = conn
            .query_row(
                "SELECT bound_round, verdict_produced FROM run_binding WHERE run = 'r1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(bound, None, "NULL = not a round-bound run");
        assert_eq!(produced, 0, "no verdict produced yet");
    }

    #[test]
    fn v5_backfills_a_goal_review_round_and_enforces_one_withheld_gate_per_entity() {
        let mut conn = Connection::open_in_memory().unwrap();
        // Simulate an on-disk v4 database with an existing goal (no goal_review row yet).
        conn.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY);")
            .unwrap();
        step_1_baseline(&conn).unwrap();
        step_2_state_engine(&conn).unwrap();
        step_3_live_execution_model(&conn).unwrap();
        step_4_domain_signal_channel(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO schema_migrations (version) VALUES (1),(2),(3),(4);
             INSERT INTO goal (id, project_id, name, branch, phase)
                 VALUES ('g1', 'proj-system', 'g', 'orc/goal/g', 'Build');",
        )
        .unwrap();

        assert_eq!(run(&mut conn).unwrap(), 9);
        // The pre-v5 goal carries a backfilled round-0 review row (NULL would be a typed hole).
        let round: i64 = conn
            .query_row(
                "SELECT round FROM goal_review WHERE goal_id = 'g1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(round, 0);
        // The withheld-gate table enforces 'at most one withheld gate per entity' via its PK.
        conn.execute(
            "INSERT INTO withheld_gate (project_id, gate_kind, on_kind, on_id, emitted_seq)
             VALUES ('proj-system', 'Merge', 'Goal', 'g1', 1)",
            [],
        )
        .unwrap();
        let dup = conn.execute(
            "INSERT INTO withheld_gate (project_id, gate_kind, on_kind, on_id, emitted_seq)
             VALUES ('proj-system', 'Delivery', 'Goal', 'g1', 2)",
            [],
        );
        assert!(
            dup.is_err(),
            "a second gate on the same entity must be rejected"
        );
        // Idempotent: a re-run applies nothing and stays at v5.
        assert_eq!(run(&mut conn).unwrap(), 9);
    }

    #[test]
    fn v6_adds_the_run_binding_role_and_the_durable_signal_cursor() {
        let mut conn = Connection::open_in_memory().unwrap();
        // An on-disk v5 database with a live run binding (role lived only in pane metadata then).
        conn.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY);")
            .unwrap();
        step_1_baseline(&conn).unwrap();
        step_2_state_engine(&conn).unwrap();
        step_3_live_execution_model(&conn).unwrap();
        step_4_domain_signal_channel(&conn).unwrap();
        step_5_goal_review_gate(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO schema_migrations (version) VALUES (1),(2),(3),(4),(5);
             INSERT INTO run_binding (run, project_id, entity_kind, entity_id)
                 VALUES ('r1', 'proj-system', 'Bead', 'b1');",
        )
        .unwrap();

        assert_eq!(run(&mut conn).unwrap(), 9);
        // The pre-v6 binding carries a NULL role (recorded from v6 on; the reconcile is conservative).
        let role: Option<String> = conn
            .query_row("SELECT role FROM run_binding WHERE run = 'r1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(role, None);
        // The durable signal cursor table exists and defaults to 0.
        conn.execute("INSERT INTO run_signal_cursor (run) VALUES ('r1')", [])
            .unwrap();
        let consumed: i64 = conn
            .query_row(
                "SELECT consumed FROM run_signal_cursor WHERE run = 'r1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(consumed, 0);
        // Idempotent: a re-run stays at v6.
        assert_eq!(run(&mut conn).unwrap(), 9);
    }

    #[test]
    fn boots_a_v1_database_to_target_applying_only_pending_steps() {
        let mut conn = Connection::open_in_memory().unwrap();
        // Simulate an on-disk v1 database: only step 1 applied.
        conn.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY);")
            .unwrap();
        step_1_baseline(&conn).unwrap();
        conn.execute("INSERT INTO schema_migrations (version) VALUES (1)", [])
            .unwrap();
        // A v1 cursor row must survive the v2 rebuild (backfilled under the system project).
        conn.execute(
            "INSERT INTO topic_cursor (topic, seq) VALUES ('fleet', 7)",
            [],
        )
        .unwrap();

        let reached = run(&mut conn).unwrap();
        assert_eq!(reached, 9);
        // The v2 write-model tables now exist.
        for t in [
            "workspace",
            "project",
            "goal",
            "bead",
            "activity_log",
            "condition",
        ] {
            let n: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [t],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "table {t} must exist after migrate");
        }
        // The cursor was rebuilt project-scoped, backfilling the v1 row under the system project.
        let (proj, seq): (String, i64) = conn
            .query_row(
                "SELECT project_id, seq FROM topic_cursor WHERE topic='fleet'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(proj, SYSTEM_PROJECT_ID);
        assert_eq!(seq, 7);
    }
}
