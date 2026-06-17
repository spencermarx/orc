//! The append-only **activity/outbox log** — a single per-project **total order** (`log_seq`) across
//! all topics, with a **per-`(project, topic)` 64-bit `seq`** derived from it that doubles as the
//! durable resume cursor (ADR-011). Projections fold the total order, so cross-topic read models (the
//! Inbox) are well-defined and "rebuild == incremental" is falsifiable.
//!
//! The wire `Seq` is a `u32` (a clean TS `number`); the durable sequence is stored as `i64` so the
//! unbounded log never wraps. The boundary cast lives at the wire edge (see `orc-api`), never here.

use rusqlite::{params, Connection};

use orc_protocol::domain::EventKind;
use orc_protocol::wire::Topic;

use crate::clock::Clock;
use crate::Result;

/// The durable key for a wire [`Topic`] in the activity log / cursor tables.
pub fn topic_key(topic: &Topic) -> String {
    match topic {
        Topic::Fleet => "fleet".to_owned(),
        Topic::AgentStream { run } => format!("agent:{run}"),
    }
}

/// The sequences assigned to one appended event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Appended {
    /// The per-project total-order position.
    pub log_seq: i64,
    /// The per-`(project, topic)` resume sequence.
    pub seq: i64,
}

/// Append a typed domain event to the activity log (within the caller's transaction), assigning the
/// per-project total order and the per-`(project, topic)` seq, and advancing the durable cursor. The
/// log is append-only and retained in full; terminal bytes never enter it (events are typed only).
/// Events not rooted in a command carry no provenance correlation.
pub fn append(
    conn: &Connection,
    clock: &dyn Clock,
    project: &str,
    topic: &str,
    event: &EventKind,
) -> Result<Appended> {
    append_caused(conn, clock, project, topic, event, None)
}

/// As [`append`], but stamping the **War-Log provenance** `caused_by` `CorrelationId` (the command that
/// rooted this event's cascade) on the row — a sibling metadata column **inert to replay** (not in the
/// `event` JSON), so rebuild-equals-incremental holds. `None` for autonomous/liveness/agent-output.
pub fn append_caused(
    conn: &Connection,
    clock: &dyn Clock,
    project: &str,
    topic: &str,
    event: &EventKind,
    caused_by: Option<&str>,
) -> Result<Appended> {
    let log_seq: i64 = conn.query_row(
        "SELECT COALESCE(MAX(log_seq), 0) + 1 FROM activity_log WHERE project_id = ?1",
        [project],
        |r| r.get(0),
    )?;
    let seq: i64 = conn.query_row(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM activity_log WHERE project_id = ?1 AND topic = ?2",
        params![project, topic],
        |r| r.get(0),
    )?;
    let json = serde_json::to_string(event)?;
    conn.execute(
        "INSERT INTO activity_log (project_id, log_seq, topic, seq, event, ts, caused_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            project,
            log_seq,
            topic,
            seq,
            json,
            clock.now_ms(),
            caused_by
        ],
    )?;
    // Advance the durable resume cursor synchronously (survives restart).
    conn.execute(
        "INSERT INTO topic_cursor (project_id, topic, seq) VALUES (?1, ?2, ?3)
         ON CONFLICT(project_id, topic) DO UPDATE SET seq = excluded.seq",
        params![project, topic, seq],
    )?;
    Ok(Appended { log_seq, seq })
}

/// The durable resume head for a `(project, topic)` — the last assigned seq, or `0` before any event.
pub fn cursor_head(conn: &Connection, project: &str, topic: &str) -> Result<i64> {
    let seq = conn
        .query_row(
            "SELECT seq FROM topic_cursor WHERE project_id = ?1 AND topic = ?2",
            params![project, topic],
            |r| r.get::<_, i64>(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })?;
    Ok(seq.unwrap_or(0))
}

/// The events on a topic strictly after `from_seq`, in seq order — the resume stream for a client at
/// that cursor (no gap, no duplicate).
pub fn read_since(
    conn: &Connection,
    project: &str,
    topic: &str,
    from_seq: i64,
) -> Result<Vec<(i64, EventKind)>> {
    let mut stmt = conn.prepare(
        "SELECT seq, event FROM activity_log
         WHERE project_id = ?1 AND topic = ?2 AND seq > ?3
         ORDER BY seq",
    )?;
    let rows = stmt
        .query_map(params![project, topic, from_seq], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(seq, json)| Ok((seq, serde_json::from_str::<EventKind>(&json)?)))
        .collect()
}

/// Every event for a project in **total order** (`log_seq`), with its topic — the input a projection
/// folds. Replaying this in order reproduces any read model exactly (rebuild == incremental).
pub fn total_order(conn: &Connection, project: &str) -> Result<Vec<(i64, String, EventKind)>> {
    let mut stmt = conn.prepare(
        "SELECT log_seq, topic, event FROM activity_log WHERE project_id = ?1 ORDER BY log_seq",
    )?;
    let rows = stmt
        .query_map([project], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(log_seq, topic, json)| {
            Ok((log_seq, topic, serde_json::from_str::<EventKind>(&json)?))
        })
        .collect()
}
