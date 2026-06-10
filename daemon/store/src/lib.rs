//! `orc-store` — the persistence layer: a normalized typed **write model**, an append-only
//! **activity/outbox log**, and read **projections** (CQRS-lite, not full event sourcing).
//!
//! Correctness-critical state lives in authoritative columns; any read model affecting a live UI
//! promise is updated synchronously in the same transaction. SQLite runs in WAL mode behind a
//! single-writer connection. `store` depends on `engine` and `protocol` (`api → store → engine`).
//!
//! Phase 0 ships the minimal boot surface the walking skeleton needs — `migrate` + a durable
//! per-topic resume cursor; the full write model lands in Phase 2.

use std::path::Path;

use rusqlite::Connection;
use thiserror::Error;

/// The current schema version applied by [`Db::migrate`].
pub const SCHEMA_VERSION: i64 = 1;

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
}

type Result<T> = std::result::Result<T, StoreError>;

/// The daemon's SQLite store (single-writer connection).
pub struct Db {
    conn: Connection,
}

impl Db {
    /// Open (or create) the database at `path` in WAL mode and run migrations (the boot `migrate`
    /// step). Identity is rebuilt from durable tmux pane metadata on reconcile, not from here.
    pub fn open(path: &Path) -> Result<Db> {
        let conn = Connection::open(path)?;
        Self::bootstrap(conn)
    }

    /// An in-memory database — for the pure projection/unit lane only.
    pub fn open_in_memory() -> Result<Db> {
        let conn = Connection::open_in_memory()?;
        Self::bootstrap(conn)
    }

    fn bootstrap(conn: Connection) -> Result<Db> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Db { conn };
        db.migrate()?;
        Ok(db)
    }

    /// Apply the schema migrations (idempotent).
    pub fn migrate(&self) -> Result<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS topic_cursor (
                 topic TEXT PRIMARY KEY,
                 seq   INTEGER NOT NULL
             );
             -- The write-intent journal (Phase-1 §6): a prompt is journaled 'pending' before it is
             -- sent and marked 'consumed' only on observed consumption, so a crash mid-write neither
             -- drops nor duplicates it. The PRIMARY KEY makes journaling idempotent (replay-once).
             CREATE TABLE IF NOT EXISTS write_intent (
                 id    TEXT PRIMARY KEY,
                 run   TEXT NOT NULL,
                 pane  TEXT NOT NULL,
                 text  TEXT NOT NULL,
                 consumed INTEGER NOT NULL DEFAULT 0
             );",
        )?;
        self.conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version) VALUES (?1)",
            [SCHEMA_VERSION],
        )?;
        Ok(())
    }

    /// Journal a write intent as **pending** (idempotent on `id` — re-journaling the same id is a
    /// no-op, so a retried send never duplicates the prompt).
    pub fn journal_write(&self, intent: &WriteIntent) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO write_intent (id, run, pane, text, consumed)
             VALUES (?1, ?2, ?3, ?4, 0)",
            rusqlite::params![intent.id, intent.run, intent.pane, intent.text],
        )?;
        Ok(())
    }

    /// Mark a write intent **consumed** — called only on *observed* consumption, so it is never
    /// replayed after a restart.
    pub fn ack_write(&self, id: &str) -> Result<()> {
        self.conn
            .execute("UPDATE write_intent SET consumed = 1 WHERE id = ?1", [id])?;
        Ok(())
    }

    /// The still-pending (un-acked) write intents — the set re-delivered exactly once on restart.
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

    /// The highest applied schema version.
    pub fn schema_version(&self) -> Result<i64> {
        let v: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )?;
        Ok(v)
    }

    /// Persist a topic's resume cursor (synchronous — the durable WS resume point).
    pub fn save_cursor(&self, topic: &str, seq: u32) -> Result<()> {
        self.conn.execute(
            "INSERT INTO topic_cursor (topic, seq) VALUES (?1, ?2)
             ON CONFLICT(topic) DO UPDATE SET seq = excluded.seq",
            rusqlite::params![topic, seq],
        )?;
        Ok(())
    }

    /// Load a topic's durable resume cursor.
    pub fn load_cursor(&self, topic: &str) -> Result<Option<u32>> {
        let seq = self
            .conn
            .query_row(
                "SELECT seq FROM topic_cursor WHERE topic = ?1",
                [topic],
                |r| r.get::<_, i64>(0),
            )
            .map(|s| s as u32);
        match seq {
            Ok(s) => Ok(Some(s)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_sets_schema_version() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
        // Idempotent.
        db.migrate().unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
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
            // Idempotent: re-journaling the same id does not duplicate it.
            db.journal_write(&intent).unwrap();
            assert_eq!(db.pending_writes().unwrap(), vec![intent.clone()]);
        }
        // "Crash" before ack → on restart the intent is still pending (replay-once).
        {
            let db = Db::open(&path).unwrap();
            let pending = db.pending_writes().unwrap();
            assert_eq!(pending, vec![intent.clone()]);
            // Deliver + observe consumption → ack.
            db.ack_write(&intent.id).unwrap();
        }
        // After ack, a restart replays nothing (not delivered twice).
        let db = Db::open(&path).unwrap();
        assert!(db.pending_writes().unwrap().is_empty());
    }

    #[test]
    fn cursor_persists_across_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("orc.sqlite");
        {
            let db = Db::open(&path).unwrap();
            assert_eq!(db.load_cursor("fleet").unwrap(), None);
            db.save_cursor("fleet", 42).unwrap();
        }
        // Reopen: the durable cursor survives (the resume point after a restart).
        let db = Db::open(&path).unwrap();
        assert_eq!(db.load_cursor("fleet").unwrap(), Some(42));
    }
}
