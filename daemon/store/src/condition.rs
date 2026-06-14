//! Condition emission + the **resolution key** + keyed auto-resolve (the authoritative condition
//! table). Reuses the deployed `ConditionKind::descriptor()` — no per-condition branching. `RESOLVED`
//! is a log entry (an `EventKind::ConditionResolved`), never a 10th kind; a resolved row keeps
//! `state='resolved' + resolved_seq` for history while the live [`crate::projection`] Inbox clears it.

use rusqlite::{params, Connection};

use orc_protocol::domain::{
    AutoResolveTrigger, Condition, ConditionCause, ConditionId, ConditionKind, EntityRef,
};

use crate::enc::{dec, enc, entity_from_parts, entity_parts};
use crate::Result;

/// Persist an emitted condition **open** with its resolution key `(auto_resolve_on, on)`. Routing and
/// the needs-you rollup derive generically from the descriptor (asserted by the protocol's own tests).
#[allow(clippy::too_many_arguments)] // a persistence helper mirroring the condition row's columns
pub fn emit(
    tx: &Connection,
    project: &str,
    id: &ConditionId,
    kind: ConditionKind,
    on: &EntityRef,
    detail: Option<&str>,
    cause: Option<ConditionCause>,
    emitted_seq: i64,
) -> Result<()> {
    let (on_kind, on_id) = entity_parts(on);
    let auto = kind.descriptor().auto_resolve_on;
    // The typed cause (3c) — `Some(Budget)` for a budget escalation, `None` where the kind is the
    // reason. Persisted so the budget circuit-breaker survives a restart with its cause.
    let cause_enc = cause.map(|c| enc(&c)).transpose()?;
    tx.execute(
        "INSERT INTO condition
           (id, project_id, kind, on_kind, on_id, detail, cause, auto_resolve_on, state, resolved_seq, emitted_seq)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'open', NULL, ?9)",
        params![
            id.as_str(),
            project,
            enc(&kind)?,
            on_kind,
            on_id,
            detail,
            cause_enc,
            enc(&auto)?,
            emitted_seq
        ],
    )?;
    Ok(())
}

/// Whether any open condition of `kind` already exists on `on` (the emit-once guard for the
/// liveness→QUESTION mapping).
pub fn open_exists(
    conn: &Connection,
    project: &str,
    kind: ConditionKind,
    on: &EntityRef,
) -> Result<bool> {
    let (on_kind, on_id) = entity_parts(on);
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM condition
         WHERE project_id = ?1 AND kind = ?2 AND on_kind = ?3 AND on_id = ?4 AND state = 'open'",
        params![project, enc(&kind)?, on_kind, on_id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// The open condition ids matching a resolution key `(trigger, on)` — the peek a resolve uses to
/// decide whether anything will change before it appends the `RESOLVED` log entry (so a no-op resolve
/// appends nothing).
pub fn open_ids_for_key(
    conn: &Connection,
    project: &str,
    trigger: AutoResolveTrigger,
    on: &EntityRef,
) -> Result<Vec<String>> {
    let (on_kind, on_id) = entity_parts(on);
    let mut stmt = conn.prepare(
        "SELECT id FROM condition
         WHERE project_id = ?1 AND auto_resolve_on = ?2 AND on_kind = ?3 AND on_id = ?4 AND state = 'open'",
    )?;
    let ids = stmt
        .query_map(params![project, enc(&trigger)?, on_kind, on_id], |r| {
            r.get::<_, String>(0)
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(ids)
}

/// Resolve **exactly the open condition(s)** matching the resolution key `(trigger, on)` — never one
/// on a different entity, never more than the matching set. Idempotent (only `state='open'` rows
/// change). Returns the resolved condition ids (empty ⇒ nothing matched ⇒ a no-op).
pub fn resolve_keyed(
    tx: &Connection,
    project: &str,
    trigger: AutoResolveTrigger,
    on: &EntityRef,
    resolved_seq: i64,
) -> Result<Vec<String>> {
    let (on_kind, on_id) = entity_parts(on);
    let auto = enc(&trigger)?;
    let mut stmt = tx.prepare(
        "SELECT id FROM condition
         WHERE project_id = ?1 AND auto_resolve_on = ?2 AND on_kind = ?3 AND on_id = ?4 AND state = 'open'",
    )?;
    let ids: Vec<String> = stmt
        .query_map(params![project, auto, on_kind, on_id], |r| {
            r.get::<_, String>(0)
        })?
        .collect::<std::result::Result<_, _>>()?;
    if ids.is_empty() {
        return Ok(vec![]);
    }
    tx.execute(
        "UPDATE condition SET state = 'resolved', resolved_seq = ?5
         WHERE project_id = ?1 AND auto_resolve_on = ?2 AND on_kind = ?3 AND on_id = ?4 AND state = 'open'",
        params![project, auto, on_kind, on_id, resolved_seq],
    )?;
    Ok(ids)
}

/// The **"Needs you"** rollup — open conditions whose descriptor counts toward it (read ≠ resolved: a
/// read-but-unresolved needs-you condition still counts until it actually resolves).
pub fn needs_you_count(conn: &Connection, project: &str) -> Result<u32> {
    let mut stmt =
        conn.prepare("SELECT kind FROM condition WHERE project_id = ?1 AND state = 'open'")?;
    let kinds: Vec<String> = stmt
        .query_map([project], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<_, _>>()?;
    let mut n = 0u32;
    for k in kinds {
        if dec::<ConditionKind>(&k)?.needs_you() {
            n += 1;
        }
    }
    Ok(n)
}

/// Whether a condition id is currently open (for idempotency assertions/tests).
pub fn is_open(conn: &Connection, id: &str) -> Result<bool> {
    let state: Option<String> = conn
        .query_row("SELECT state FROM condition WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })?;
    Ok(state.as_deref() == Some("open"))
}

/// Read an open condition back as the deployed [`Condition`] domain type (for projections/queries).
pub fn read_condition(conn: &Connection, id: &str) -> Result<Option<Condition>> {
    let row = conn
        .query_row(
            "SELECT id, kind, on_kind, on_id, detail, cause FROM condition WHERE id = ?1 AND state = 'open'",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                ))
            },
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })?;
    match row {
        None => Ok(None),
        Some((id, kind, on_kind, on_id, detail, cause)) => Ok(Some(Condition {
            id: ConditionId::new(id),
            kind: dec::<ConditionKind>(&kind)?,
            on: entity_from_parts(&on_kind, &on_id)?,
            detail,
            cause: cause.map(|c| dec::<ConditionCause>(&c)).transpose()?,
        })),
    }
}
