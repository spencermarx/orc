//! Read **projections** — deterministic folds over the activity log's single **total order**,
//! materialized by the store (the engine stays zero-I/O). The keystone is the live, auto-clearing
//! **Inbox queue** (`Routing::Inbox` open conditions). Every projection carries a **version**; bumping
//! it forces a rebuild on the next boot. The live path and the rebuild use the **same** `apply_event`,
//! so "rebuild == incremental" holds by construction.

use rusqlite::{params, Connection};

use orc_protocol::domain::{
    Condition, ConditionCause, ConditionId, ConditionKind, EventKind, Routing,
};

use crate::activity;
use crate::enc::{dec, enc, entity_from_parts, entity_parts};
use crate::Result;

/// The Inbox projection version. Bump to force a rebuild from the log on the next boot. Bumped to 2
/// for `add-ui-read-projections`: the projection now carries the condition `cause` (rebuilt from the
/// `ConditionEmitted` log events) and admits `routing ∈ {Inbox, InboxNotice}`.
pub const INBOX_VERSION: i64 = 2;
const INBOX_NAME: &str = "inbox";

/// One row of the live Inbox queue projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxItem {
    pub condition: Condition,
    /// 1 if it counts toward "Needs you" (read ≠ resolved).
    pub needs_you: bool,
    /// Total-order position of the emit (the stable queue ordering).
    pub emitted_seq: i64,
}

/// Apply one event to the Inbox projection (within the caller's transaction). Used by **both** the
/// live command path and the from-scratch rebuild, so the two can never diverge. Exhaustive over the
/// condition events; everything else is a no-op for this projection.
pub fn apply_event(tx: &Connection, project: &str, log_seq: i64, event: &EventKind) -> Result<()> {
    match event {
        EventKind::ConditionEmitted {
            condition,
            kind,
            on,
            detail,
            // The typed cause (3c) is carried on the Inbox row so the §12 row shows its budget identity
            // (e.g. a `BudgetAlert`/`Escalation` with `cause = Budget`) — reproduced on rebuild from the
            // `ConditionEmitted` log events (rebuild-equals-incremental holds).
            cause,
        } => {
            let d = kind.descriptor();
            // The Inbox admits actionable rows (`Inbox`) AND non-pausing notices (`InboxNotice`);
            // `Ambient` FYI conditions route to their node badge only (never the Inbox).
            if matches!(d.routing, Routing::Inbox | Routing::InboxNotice) {
                let (on_kind, on_id) = entity_parts(on);
                tx.execute(
                    "INSERT OR REPLACE INTO inbox
                       (condition_id, project_id, kind, on_kind, on_id, detail, cause, needs_you, emitted_seq)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        condition.as_str(),
                        project,
                        enc(kind)?,
                        on_kind,
                        on_id,
                        detail,
                        cause.as_ref().map(enc).transpose()?,
                        kind.needs_you() as i64,
                        log_seq
                    ],
                )?;
            }
        }
        EventKind::ConditionResolved { trigger, on } => {
            // Clear exactly the Inbox rows on `on` whose kind auto-resolves on this trigger — the same
            // resolution key the authoritative table uses, derived from each row's stored kind.
            let (on_kind, on_id) = entity_parts(on);
            let mut stmt = tx.prepare(
                "SELECT condition_id, kind FROM inbox
                 WHERE project_id = ?1 AND on_kind = ?2 AND on_id = ?3",
            )?;
            let rows: Vec<(String, String)> = stmt
                .query_map(params![project, on_kind, on_id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?
                .collect::<std::result::Result<_, _>>()?;
            for (cid, kind) in rows {
                if dec::<ConditionKind>(&kind)?.descriptor().auto_resolve_on == *trigger {
                    tx.execute("DELETE FROM inbox WHERE condition_id = ?1", [cid])?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// The live Inbox queue for a project, in emit order (the served read model; rendering is Phase 4).
pub fn inbox(conn: &Connection, project: &str) -> Result<Vec<InboxItem>> {
    let mut stmt = conn.prepare(
        "SELECT condition_id, kind, on_kind, on_id, detail, cause, needs_you, emitted_seq
         FROM inbox WHERE project_id = ?1 ORDER BY emitted_seq",
    )?;
    let rows = stmt
        .query_map([project], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(
            |(cid, kind, on_kind, on_id, detail, cause, needs_you, emitted_seq)| {
                Ok(InboxItem {
                    condition: Condition {
                        id: ConditionId::new(cid),
                        kind: dec::<ConditionKind>(&kind)?,
                        on: entity_from_parts(&on_kind, &on_id)?,
                        detail,
                        // The typed cause survives the projection (reproduced on rebuild from the
                        // `ConditionEmitted` log events) — the §12 Inbox row shows its budget identity.
                        cause: cause.map(|c| dec::<ConditionCause>(&c)).transpose()?,
                    },
                    needs_you: needs_you != 0,
                    emitted_seq,
                })
            },
        )
        .collect()
}

/// Rebuild every projection whose stored version lags the code version (the read side of boot). On a
/// match, this is a no-op; on a bump, the projection is rebuilt from the activity log in total order.
pub fn rebuild_if_stale(conn: &mut Connection) -> Result<()> {
    let stored: Option<i64> = conn
        .query_row(
            "SELECT version FROM projection_version WHERE name = ?1",
            [INBOX_NAME],
            |r| r.get(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })?;
    if stored == Some(INBOX_VERSION) {
        return Ok(());
    }
    rebuild_inbox(conn)?;
    conn.execute(
        "INSERT INTO projection_version (name, version) VALUES (?1, ?2)
         ON CONFLICT(name) DO UPDATE SET version = excluded.version",
        params![INBOX_NAME, INBOX_VERSION],
    )?;
    Ok(())
}

/// Rebuild the Inbox projection from scratch by folding every project's total order.
pub fn rebuild_inbox(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM inbox", [])?;
    let projects: Vec<String> = {
        let mut stmt = tx.prepare("SELECT id FROM project")?;
        let v = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        v
    };
    for p in projects {
        for (log_seq, _topic, event) in activity::total_order(&tx, &p)? {
            apply_event(&tx, &p, log_seq, &event)?;
        }
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::FixedClock;
    use crate::{activity, migrate};
    use orc_protocol::domain::{BeadId, ConditionCause, ConditionId, EntityRef};
    use rusqlite::Connection;

    fn seed_project(conn: &Connection) {
        conn.execute(
            "INSERT INTO project (id, workspace, name, autonomy, kind, repo_path, worktree_root)
             VALUES ('p1', ?1, 'p', 'Yolo', 'real', '/tmp/repo', '/tmp/worktrees')",
            [migrate::SYSTEM_WORKSPACE_ID],
        )
        .unwrap();
    }

    #[test]
    fn the_inbox_projection_carries_cause_through_a_rebuild() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate::run(&mut conn).unwrap();
        seed_project(&conn);
        let clock = FixedClock::at(1);
        // A budget escalation carries its typed cause; the Inbox projection must surface it.
        let ev = EventKind::ConditionEmitted {
            condition: ConditionId::new("c1"),
            kind: ConditionKind::Escalation,
            on: EntityRef::Bead(BeadId::new("b1")),
            detail: None,
            cause: Some(ConditionCause::Budget),
        };
        let a = activity::append(&conn, &clock, "p1", "fleet", &ev).unwrap();
        apply_event(&conn, "p1", a.log_seq, &ev).unwrap();
        assert_eq!(
            inbox(&conn, "p1").unwrap()[0].condition.cause,
            Some(ConditionCause::Budget),
            "the live projection carries the cause"
        );
        // Rebuild from the log: the cause is reproduced from the ConditionEmitted event.
        rebuild_inbox(&mut conn).unwrap();
        assert_eq!(
            inbox(&conn, "p1").unwrap()[0].condition.cause,
            Some(ConditionCause::Budget),
            "rebuild reproduces the cause (rebuild == incremental)"
        );
    }

    #[test]
    fn a_stale_projection_version_rebuilds_on_boot() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate::run(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO project (id, workspace, name, autonomy, kind, repo_path, worktree_root)
             VALUES ('p1', ?1, 'p', 'Yolo', 'real', '/tmp/repo', '/tmp/worktrees')",
            [migrate::SYSTEM_WORKSPACE_ID],
        )
        .unwrap();
        let clock = FixedClock::at(1);
        let ev = EventKind::ConditionEmitted {
            condition: ConditionId::new("c1"),
            kind: ConditionKind::Question,
            on: EntityRef::Bead(BeadId::new("b1")),
            detail: None,
            cause: None,
        };
        let a = activity::append(&conn, &clock, "p1", "fleet", &ev).unwrap();
        apply_event(&conn, "p1", a.log_seq, &ev).unwrap();
        assert_eq!(inbox(&conn, "p1").unwrap().len(), 1);

        // Simulate a stale projection + a wiped materialization (a version bump).
        conn.execute(
            "INSERT INTO projection_version (name, version) VALUES (?1, 0)
             ON CONFLICT(name) DO UPDATE SET version = 0",
            [INBOX_NAME],
        )
        .unwrap();
        conn.execute("DELETE FROM inbox", []).unwrap();
        assert_eq!(inbox(&conn, "p1").unwrap().len(), 0);

        // Boot rebuild: the stale version forces a fold over the log, restoring the Inbox.
        rebuild_if_stale(&mut conn).unwrap();
        assert_eq!(inbox(&conn, "p1").unwrap().len(), 1);
        let v: i64 = conn
            .query_row(
                "SELECT version FROM projection_version WHERE name = ?1",
                [INBOX_NAME],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(v, INBOX_VERSION);
    }
}
