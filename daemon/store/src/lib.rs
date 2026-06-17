//! `orc-store` — the persistence layer: a normalized typed **write model** (the system of record), an
//! append-only **activity/outbox log**, and read **projections** (CQRS-lite, not full event sourcing).
//!
//! Correctness-critical state lives in **authoritative columns** ([`crate::model::BeadReview`]'s round
//! counter, condition state); any read model affecting a live-UI promise is updated **synchronously in
//! the same transaction** (the Inbox queue). SQLite runs in WAL + `synchronous=NORMAL` behind a
//! single-writer connection. `store` depends on `engine` and `protocol` (`api → store → engine`).
//!
//! The boot order is **migrate-write → integrity-check (fail-fast) → migrate/rebuild-read → reconcile
//! → resume**: [`Db::open`] performs migrate → integrity-check → projection rebuild; the effectful
//! reconcile (git merges) and resume (subscriptions) run in the composition root with their effects.

use std::path::Path;

use rusqlite::Connection;
use thiserror::Error;

pub mod activity;
pub mod clock;
pub mod condition;
pub mod cost;
mod enc;
pub mod git;
pub mod hydrate;
pub mod ids;
pub mod migrate;
pub mod model;
pub mod projection;
pub mod query;
pub mod seam;
pub mod work;

pub use activity::{topic_key, Appended};
pub use clock::{Clock, FixedClock, SystemClock};
pub use git::{
    bead_identity, execute_git_op, reconcilable_ff_merge, reconcile_merges, GitError, GitFeedback,
    GitTopology, MergeIntent, MergeOutcome,
};
pub use hydrate::RunBinding;
pub use migrate::{SYSTEM_PROJECT_ID, SYSTEM_WORKSPACE_ID};
pub use model::RepoLocation;
pub use projection::InboxItem;
pub use seam::{AppendedEvent, Applied};
pub use work::{ReadyBead, WorkTracking};

/// The current write-schema version applied by [`Db::migrate`] (UI read-projections → 8).
pub const SCHEMA_VERSION: i64 = 9;

/// A journaled prompt-delivery intent (Phase-1 §6). Recorded pending before the prompt is sent and
/// acked only on observed consumption, so a crash mid-write replays it exactly once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteIntent {
    pub id: String,
    pub run: String,
    pub pane: String,
    pub text: String,
}

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    /// The boot integrity-check found a corrupt database — boot halts (never serves corrupt state).
    #[error("database integrity check failed: {0}")]
    Integrity(String),
    /// A write was rejected because it would violate a domain invariant (e.g. a dependency cycle).
    #[error("rejected: {0}")]
    Rejected(String),
    /// A git-topology operation failed (the cross-system merge side).
    #[error("git: {0}")]
    Git(#[from] git::GitError),
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// The daemon's SQLite store (single-writer connection) with its injected [`Clock`].
pub struct Db {
    conn: Connection,
    clock: Box<dyn Clock>,
    /// The **War-Log provenance correlation** stamped on appends for the current command cascade — set
    /// by the imperative shell at the cascade root (under the connection lock the single-writer
    /// connection IS) and cleared after, so every append in one command's post-commit re-feed carries
    /// the same `caused_by` while autonomous/liveness appends carry NULL. Never threaded through the
    /// pure engine fold, never inside the `EventKind` JSON.
    current_correlation: Option<orc_protocol::domain::CorrelationId>,
}

impl Db {
    /// Open (or create) the database at `path` and run the full boot store-side: WAL pragmas →
    /// migrate-write → integrity-check (fail-fast) → migrate/rebuild read projections. Uses the
    /// production [`SystemClock`].
    pub fn open(path: &Path) -> Result<Db> {
        Self::open_with_clock(path, Box::new(SystemClock))
    }

    /// Open with an injected clock (deterministic store timestamps in tests).
    pub fn open_with_clock(path: &Path, clock: Box<dyn Clock>) -> Result<Db> {
        let conn = Connection::open(path)?;
        Self::bootstrap(conn, clock)
    }

    /// An in-memory database (the pure projection/unit lane).
    pub fn open_in_memory() -> Result<Db> {
        Self::open_in_memory_with_clock(Box::new(SystemClock))
    }

    /// An in-memory database with an injected clock.
    pub fn open_in_memory_with_clock(clock: Box<dyn Clock>) -> Result<Db> {
        let conn = Connection::open_in_memory()?;
        Self::bootstrap(conn, clock)
    }

    fn bootstrap(conn: Connection, clock: Box<dyn Clock>) -> Result<Db> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let mut db = Db {
            conn,
            clock,
            current_correlation: None,
        };
        // Boot order (store side): migrate write schema → integrity-check → migrate/rebuild read.
        db.migrate()?;
        db.integrity_check()?;
        db.rebuild_projections_if_stale()?;
        Ok(db)
    }

    /// The store's injected wall-clock now, in epoch milliseconds — the single time source the cost
    /// monthly-window floor reads (clock-as-data; the edge passes this to `orc_cost`, never an ambient
    /// `SystemTime::now`).
    pub fn clock_now_ms(&self) -> i64 {
        self.clock.now_ms()
    }

    /// Stamp (or clear) the **War-Log provenance correlation** for the current command cascade. The
    /// imperative shell sets it from `Command.id` at the cascade root (under the connection lock) and
    /// clears it (`None`) once the command completes, so a command's appends carry its correlation and
    /// autonomous/liveness appends carry NULL. The lock serializes cascades → the stamp is unambiguous.
    pub fn set_correlation(&mut self, correlation: Option<orc_protocol::domain::CorrelationId>) {
        self.current_correlation = correlation;
    }

    /// Apply pending versioned migration steps in order (idempotent), reaching [`SCHEMA_VERSION`].
    pub fn migrate(&mut self) -> Result<()> {
        let reached = migrate::run(&mut self.conn)?;
        debug_assert_eq!(reached, SCHEMA_VERSION);
        Ok(())
    }

    /// The boot integrity-check: a corrupt database **halts boot** with a typed error (never serves).
    pub fn integrity_check(&self) -> Result<()> {
        let result: String = self
            .conn
            .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))?;
        if result == "ok" {
            Ok(())
        } else {
            Err(StoreError::Integrity(result))
        }
    }

    /// Rebuild any projection whose stored version lags the code's version (the read side of boot):
    /// migrate-write → integrity-check → **migrate/rebuild read** → reconcile → resume.
    fn rebuild_projections_if_stale(&mut self) -> Result<()> {
        projection::rebuild_if_stale(&mut self.conn)
    }

    /// Rebuild a projection from the activity log unconditionally (test/ops affordance for the
    /// rebuild == incremental property).
    pub fn rebuild_inbox(&mut self) -> Result<()> {
        projection::rebuild_inbox(&mut self.conn)
    }

    /// A WAL-safe consistent snapshot of the live database to `dest` (online backup; the daemon may
    /// keep running). Uses `VACUUM INTO`, which checkpoints and writes a single clean file.
    pub fn backup(&self, dest: &Path) -> Result<()> {
        self.conn
            .execute("VACUUM INTO ?1", [dest.to_string_lossy().as_ref()])?;
        Ok(())
    }

    /// The highest applied write-schema version.
    pub fn schema_version(&self) -> Result<i64> {
        let v: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )?;
        Ok(v)
    }

    // ── Activity log: the durable publish primitive + the resume read ─────────────────────────────

    /// Append a typed domain event to the activity log in one transaction (the durable publish
    /// primitive that replaces the in-memory topic log). Returns the assigned total-order `log_seq`
    /// and the per-`(project, topic)` resume `seq`, and advances the durable cursor synchronously.
    pub fn append_event(
        &mut self,
        project: &str,
        topic: &str,
        event: &orc_protocol::domain::EventKind,
    ) -> Result<Appended> {
        let tx = self.conn.transaction()?;
        let appended = activity::append(&tx, self.clock.as_ref(), project, topic, event)?;
        tx.commit()?;
        Ok(appended)
    }

    /// The events on a `(project, topic)` strictly after `from_seq`, in seq order — the resume tail.
    pub fn read_since(
        &self,
        project: &str,
        topic: &str,
        from_seq: i64,
    ) -> Result<Vec<(i64, orc_protocol::domain::EventKind)>> {
        activity::read_since(&self.conn, project, topic, from_seq)
    }

    // ── Phase-1 write-intent journal (unchanged; the prompt-delivery replay-once journal) ──────────

    /// Journal a write intent as **pending** (idempotent on `id`).
    pub fn journal_write(&self, intent: &WriteIntent) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO write_intent (id, run, pane, text, consumed)
             VALUES (?1, ?2, ?3, ?4, 0)",
            rusqlite::params![intent.id, intent.run, intent.pane, intent.text],
        )?;
        Ok(())
    }

    /// Mark a write intent **consumed** (only on observed consumption).
    pub fn ack_write(&self, id: &str) -> Result<()> {
        self.conn
            .execute("UPDATE write_intent SET consumed = 1 WHERE id = ?1", [id])?;
        Ok(())
    }

    /// The still-pending write intents — re-delivered exactly once on restart.
    pub fn pending_writes(&self) -> Result<Vec<WriteIntent>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, run, pane, text FROM write_intent WHERE consumed = 0 ORDER BY rowid",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(WriteIntent {
                    id: r.get(0)?,
                    run: r.get(1)?,
                    pane: r.get(2)?,
                    text: r.get(3)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    // ── Durable resume cursor (project-scoped per ADR-011 + multi-project isolation) ───────────────

    /// The durable resume head for a `(project, topic)` (`0` before any event). Survives restart.
    pub fn load_cursor(&self, project: &str, topic: &str) -> Result<i64> {
        activity::cursor_head(&self.conn, project, topic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_reaches_the_target_schema_and_is_idempotent() {
        let mut db = Db::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
        db.migrate().unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    }

    #[test]
    fn integrity_check_passes_on_a_fresh_db() {
        let db = Db::open_in_memory().unwrap();
        db.integrity_check().unwrap();
    }

    #[test]
    fn write_intent_journal_replays_exactly_once_across_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("orc.sqlite");
        let intent = WriteIntent {
            id: "w1".into(),
            run: "r1".into(),
            pane: "%1".into(),
            text: "do the thing".into(),
        };
        {
            let db = Db::open(&path).unwrap();
            db.journal_write(&intent).unwrap();
            db.journal_write(&intent).unwrap();
            assert_eq!(db.pending_writes().unwrap(), vec![intent.clone()]);
        }
        {
            let db = Db::open(&path).unwrap();
            assert_eq!(db.pending_writes().unwrap(), vec![intent.clone()]);
            db.ack_write(&intent.id).unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert!(db.pending_writes().unwrap().is_empty());
    }

    #[test]
    fn backup_produces_a_readable_snapshot_while_open() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("orc.sqlite");
        let snap = dir.path().join("backup.sqlite");
        let db = Db::open(&src).unwrap();
        db.backup(&snap).unwrap();
        // The snapshot opens cleanly and is already at v2.
        let restored = Db::open(&snap).unwrap();
        assert_eq!(restored.schema_version().unwrap(), SCHEMA_VERSION);
    }

    use orc_protocol::domain::EventKind;

    fn fleet_event(n: u32) -> EventKind {
        EventKind::AgentOutput {
            run: orc_protocol::domain::RunId::new("r1"),
            bytes: orc_protocol::domain::TerminalBytes::new(format!("chunk-{n}")),
        }
    }

    #[test]
    fn activity_resume_survives_restart_with_no_gap_or_duplicate() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("orc.sqlite");
        let p = SYSTEM_PROJECT_ID;
        {
            let mut db = Db::open(&path).unwrap();
            for n in 1..=5 {
                db.append_event(p, "fleet", &fleet_event(n)).unwrap();
            }
            // The durable cursor head is the last assigned seq.
            assert_eq!(db.load_cursor(p, "fleet").unwrap(), 5);
        }
        // Restart: a client that recorded cursor 3 resumes with exactly 4,5 (no gap, no dup).
        let db = Db::open(&path).unwrap();
        let tail = db.read_since(p, "fleet", 3).unwrap();
        let seqs: Vec<i64> = tail.iter().map(|(s, _)| *s).collect();
        assert_eq!(seqs, vec![4, 5]);
        // The durable head survived the restart.
        assert_eq!(db.load_cursor(p, "fleet").unwrap(), 5);
    }

    #[test]
    fn a_query_cannot_leak_across_projects() {
        let mut db = Db::open_in_memory().unwrap();
        // A second project under the same workspace.
        db.conn
            .execute(
                "INSERT INTO project (id, workspace, name, autonomy, kind, repo_path, worktree_root)
                 VALUES ('proj-b', ?1, 'b', 'Yolo', 'real', '/tmp/repo', '/tmp/worktrees')",
                [SYSTEM_WORKSPACE_ID],
            )
            .unwrap();
        db.append_event(SYSTEM_PROJECT_ID, "fleet", &fleet_event(1))
            .unwrap();
        db.append_event("proj-b", "fleet", &fleet_event(2)).unwrap();
        // Each project's log is independent: per-topic seq restarts at 1, and a read is scoped.
        let a = db.read_since(SYSTEM_PROJECT_ID, "fleet", 0).unwrap();
        let b = db.read_since("proj-b", "fleet", 0).unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(b.len(), 1);
        assert_eq!(a[0].0, 1);
        assert_eq!(b[0].0, 1);
        assert_ne!(
            a[0].1, b[0].1,
            "project B's event must not appear in project A"
        );
    }

    #[test]
    fn a_corrupt_database_halts_boot_with_a_typed_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("orc.sqlite");
        {
            let _db = Db::open(&path).unwrap();
        }
        // Corrupt the SQLite header magic — boot must halt with a typed error, never serve.
        let mut bytes = std::fs::read(&path).unwrap();
        for b in bytes.iter_mut().take(16) {
            *b = 0;
        }
        std::fs::write(&path, &bytes).unwrap();
        assert!(Db::open(&path).is_err(), "corrupt DB must halt boot");
    }
}
