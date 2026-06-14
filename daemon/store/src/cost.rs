//! **Cost persistence + rollups** (3c) — the `cost_turn` leaf and the spend `SUM`s up the entity FK
//! chain. The cost bounded context's *logic* lives in `orc-cost` (protocol-only); the *persistence* is
//! here. A turn is written **idempotently** (`INSERT OR IGNORE` on the `(run, turn_index)` primary key),
//! so re-ingesting a re-read transcript after a restart never double-counts. Spend rolls up via
//! `run_binding.project_id` (the run→project edge of the Run→Bead→Goal→Project→Workspace chain) — a
//! `Workspace` total joins `project.workspace`, windowed by `at_ms` for the monthly cap.

use rusqlite::params;

use orc_protocol::domain::{CostFigure, ProjectId, RunId, WorkspaceId};

use crate::enc::enc;
use crate::{Db, Result};

impl Db {
    /// Persist one observed cost turn, **idempotently** (the `(run, turn_index)` PK is the backstop —
    /// a duplicate is ignored, never double-counted). Returns whether a new row was written. The
    /// honest availability union: `cost_usd`/`tokens` are `NULL` iff the figure is `Unavailable` (never
    /// a fabricated `$0`).
    pub fn insert_cost_turn(
        &self,
        run: &RunId,
        turn_index: u32,
        figure: &CostFigure,
        at_ms: i64,
    ) -> Result<bool> {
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
    use orc_protocol::domain::{AgentRole, EntityRef, Harness};

    fn db_with_project() -> (Db, ProjectId, WorkspaceId) {
        let db = Db::open_in_memory().unwrap();
        let ws = WorkspaceId::new("ws-system");
        let project = ProjectId::new(crate::SYSTEM_PROJECT_ID);
        (db, project, ws)
    }

    #[test]
    fn cost_turns_roll_up_per_project_and_are_idempotent() {
        let (mut db, project, ws) = db_with_project();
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
        assert!(db
            .insert_cost_turn(
                &run,
                0,
                &CostFigure::Known {
                    cost_usd: 1.5,
                    tokens: 100
                },
                1000
            )
            .unwrap());
        assert!(db
            .insert_cost_turn(&run, 1, &CostFigure::Unavailable, 1001)
            .unwrap());
        // Re-ingesting turn 0 (a transcript re-read) is absorbed — no double-count.
        assert!(!db
            .insert_cost_turn(
                &run,
                0,
                &CostFigure::Known {
                    cost_usd: 9.9,
                    tokens: 999
                },
                2000
            )
            .unwrap());
        assert_eq!(db.project_spend_usd(&project).unwrap(), 1.5);
        // The workspace rollup windows by time: a `since` after the turns sees nothing.
        assert_eq!(db.workspace_spend_usd(&ws, 0).unwrap(), 1.5);
        assert_eq!(db.workspace_spend_usd(&ws, 5000).unwrap(), 0.0);
    }
}
