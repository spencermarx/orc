//! **Cost persistence + rollups** (3c) — the `cost_turn` leaf and the spend `SUM`s up the entity FK
//! chain. The cost bounded context's *logic* lives in `orc-cost` (protocol-only); the *persistence* is
//! here. A turn is written **idempotently** (`INSERT OR IGNORE` on the `(run, turn_index)` primary key),
//! so re-ingesting a re-read transcript after a restart never double-counts. Spend rolls up via
//! `run_binding.project_id` (the run→project edge of the Run→Bead→Goal→Project→Workspace chain) — a
//! `Workspace` total joins `project.workspace`, windowed by `at_ms` for the monthly cap.

use rusqlite::params;

use orc_protocol::domain::{CostFigure, EntityRef, ProjectId, RunId, WorkspaceId};

use crate::enc::enc;
use crate::{Db, Result};

impl Db {
    /// Persist one observed cost turn, **idempotently** (the `(run, turn_index)` PK is the backstop —
    /// a duplicate is ignored, never double-counted). Returns whether a new row was written. The
    /// honest availability union: `cost_usd`/`tokens` are `NULL` iff the figure is `Unavailable` (never
    /// a fabricated `$0`). The turn is stamped with the store's injected **wall-clock** [`Clock`] (the
    /// same source the monthly-window query floors against) — never the supervisor's uptime-relative
    /// observation time, so the workspace monthly cap windows honestly across a calendar boundary.
    pub fn insert_cost_turn(
        &self,
        run: &RunId,
        turn_index: u32,
        figure: &CostFigure,
    ) -> Result<bool> {
        let at_ms = self.clock.now_ms();
        let availability = enc(&figure.tag())?;
        let changed = self.conn.execute(
            "INSERT OR IGNORE INTO cost_turn (run, turn_index, availability, cost_usd, tokens, at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                run.as_str(),
                turn_index,
                availability,
                figure.cost_usd(),
                figure.tokens(),
                at_ms,
            ],
        )?;
        Ok(changed > 0)
    }

    /// The total spend (USD) rolled up for a project — every cost turn of a run bound to the project
    /// (the run→project edge of the FK chain). `NULL` (`Unavailable`) turns contribute nothing.
    pub fn project_spend_usd(&self, project: &ProjectId) -> Result<f64> {
        let spend: f64 = self.conn.query_row(
            "SELECT COALESCE(SUM(ct.cost_usd), 0.0) FROM cost_turn ct
             JOIN run_binding rb ON rb.run = ct.run
             WHERE rb.project_id = ?1",
            [project.as_str()],
            |r| r.get(0),
        )?;
        Ok(spend)
    }

    /// The **honest rolled-up cost figure** for an entity scope (the `Cost{scope}` query) — summed over
    /// the persisted `cost_turn` leaf for every run contributing to the scope (Run → its turns; Bead →
    /// runs bound to it; Goal → runs bound to it **or** to its beads; Project → all its runs; Workspace
    /// → all its projects' runs, windowed since `since_ms`). The availability is honest: `Unavailable`
    /// when no Known/Estimated telemetry contributed (**never a fabricated `$0`**), `Estimated` if any
    /// contributing turn was estimated, else `Known`. `since_ms` windows the workspace monthly meter
    /// (`None` = all time, for the contained scopes).
    pub fn cost_rollup_figure(
        &self,
        scope: &EntityRef,
        since_ms: Option<i64>,
    ) -> Result<CostFigure> {
        // The per-scope row filter over `cost_turn ct` (joined to `run_binding rb` where the scope is
        // an entity, not a run). `since_ms` windows the workspace monthly meter.
        let (join, where_sql, id): (&str, String, String) = match scope {
            EntityRef::Workspace(ws) => (
                "JOIN run_binding rb ON rb.run = ct.run JOIN project p ON p.id = rb.project_id",
                "p.workspace = ?1".to_owned(),
                ws.to_string(),
            ),
            EntityRef::Project(p) => (
                "JOIN run_binding rb ON rb.run = ct.run",
                "rb.project_id = ?1".to_owned(),
                p.to_string(),
            ),
            EntityRef::Goal(g) => (
                "JOIN run_binding rb ON rb.run = ct.run",
                "((rb.entity_kind = 'Goal' AND rb.entity_id = ?1)
                  OR (rb.entity_kind = 'Bead' AND rb.entity_id IN
                       (SELECT id FROM bead WHERE goal_id = ?1)))"
                    .to_owned(),
                g.to_string(),
            ),
            EntityRef::Bead(b) => (
                "JOIN run_binding rb ON rb.run = ct.run",
                "rb.entity_kind = 'Bead' AND rb.entity_id = ?1".to_owned(),
                b.to_string(),
            ),
        };
        let since_clause = if since_ms.is_some() {
            " AND ct.at_ms >= ?2"
        } else {
            ""
        };
        let sql = format!(
            "SELECT COALESCE(SUM(ct.cost_usd), 0.0), COALESCE(SUM(ct.tokens), 0),
                    SUM(CASE WHEN ct.availability = 'Known' THEN 1 ELSE 0 END),
                    SUM(CASE WHEN ct.availability = 'Estimated' THEN 1 ELSE 0 END)
             FROM cost_turn ct {join} WHERE {where_sql}{since_clause}"
        );
        let map = |r: &rusqlite::Row| -> rusqlite::Result<(f64, i64, i64, i64)> {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2).unwrap_or(0),
                r.get(3).unwrap_or(0),
            ))
        };
        let (cost, tokens, known, estimated): (f64, i64, i64, i64) = match since_ms {
            Some(since) => self.conn.query_row(&sql, params![id, since], map)?,
            None => self.conn.query_row(&sql, params![id], map)?,
        };
        let tokens = tokens.max(0) as u64;
        Ok(if known == 0 && estimated == 0 {
            // No machine-readable cost contributed — honestly Unavailable, never a fabricated $0.
            CostFigure::Unavailable
        } else if estimated > 0 {
            CostFigure::Estimated {
                cost_usd: cost,
                tokens,
            }
        } else {
            CostFigure::Known {
                cost_usd: cost,
                tokens,
            }
        })
    }

    /// The total spend (USD) rolled up for a workspace **since** `since_ms` (the monthly window for the
    /// workspace cap) — every cost turn of a run bound to a project in the workspace.
    pub fn workspace_spend_usd(&self, workspace: &WorkspaceId, since_ms: i64) -> Result<f64> {
        let spend: f64 = self.conn.query_row(
            "SELECT COALESCE(SUM(ct.cost_usd), 0.0) FROM cost_turn ct
             JOIN run_binding rb ON rb.run = ct.run
             JOIN project p ON p.id = rb.project_id
             WHERE p.workspace = ?1 AND ct.at_ms >= ?2",
            params![workspace.as_str(), since_ms],
            |r| r.get(0),
        )?;
        Ok(spend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FixedClock;
    use orc_protocol::domain::{AgentRole, EntityRef, Harness};

    #[test]
    fn cost_turns_roll_up_per_project_and_are_idempotent() {
        // A pinned wall-clock so the turn timestamps (now stamped from the store clock) are
        // deterministic — the monthly-window query floors against this same source.
        let clock = FixedClock::at(1000);
        let mut db = Db::open_in_memory_with_clock(Box::new(clock.clone())).unwrap();
        let ws = WorkspaceId::new("ws-system");
        let project = ProjectId::new(crate::SYSTEM_PROJECT_ID);
        // Bind a run to the (system) project, then ingest two turns.
        let run = RunId::new("r-cost");
        db.apply_spawn(
            &orc_protocol::domain::IdempotencyKey::new("k-spawn"),
            &run,
            &EntityRef::Project(project.clone()),
            AgentRole::Engineer,
            Harness::Fake,
        )
        .unwrap();
        // turn 0 stamped at 1000.
        assert!(db
            .insert_cost_turn(
                &run,
                0,
                &CostFigure::Known {
                    cost_usd: 1.5,
                    tokens: 100
                },
            )
            .unwrap());
        clock.advance(1); // 1001
        assert!(db
            .insert_cost_turn(&run, 1, &CostFigure::Unavailable)
            .unwrap());
        // Re-ingesting turn 0 (a transcript re-read) is absorbed — no double-count (the PK dedupes;
        // the current clock value is irrelevant to an ignored insert).
        clock.advance(999); // 2000
        assert!(!db
            .insert_cost_turn(
                &run,
                0,
                &CostFigure::Known {
                    cost_usd: 9.9,
                    tokens: 999
                },
            )
            .unwrap());
        assert_eq!(db.project_spend_usd(&project).unwrap(), 1.5);
        // The workspace rollup windows by time: turns stamped at 1000/1001; a `since` after them
        // sees nothing (the monthly-window behavior the wall-clock cap relies on).
        assert_eq!(db.workspace_spend_usd(&ws, 0).unwrap(), 1.5);
        assert_eq!(db.workspace_spend_usd(&ws, 5000).unwrap(), 0.0);
    }
}
