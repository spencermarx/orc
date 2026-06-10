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
];

/// Apply every pending step in order, each in its own transaction. Returns the version reached.
pub fn run(conn: &mut Connection) -> rusqlite::Result<i64> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY);",
    )?;
    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_is_two() {
        assert_eq!(target_version(), 2);
    }

    #[test]
    fn fresh_db_migrates_straight_to_target() {
        let mut conn = Connection::open_in_memory().unwrap();
        let reached = run(&mut conn).unwrap();
        assert_eq!(reached, 2);
        let v: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(v, 2);
    }

    #[test]
    fn boots_a_v1_database_to_v2_applying_only_pending_steps() {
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
        assert_eq!(reached, 2);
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
