//! Work-tracking in **SQLite** behind a [`WorkTracking`] trait (ADR-002; Beads/Dolt dropped, no
//! cross-store mirror). Beads carry a `status` + nullable `assignee`; dependencies form a **DAG** with
//! **write-time cycle rejection**; the **`ready`** query returns unassigned beads whose dependencies
//! are all *done* (status `Done` **and** a recorded ff-merge — see [`crate::git`]).

use rusqlite::{params, Connection};
use std::collections::HashSet;

use orc_protocol::domain::{BeadId, GoalId, ProjectId};

use crate::enc::enc;
use crate::{Db, Result};

/// A bead the `ready` query returns: unassigned with all dependencies done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyBead {
    pub id: BeadId,
    pub goal: GoalId,
    pub title: String,
}

/// The work-tracking interface (the shipped default is the SQLite impl on [`Db`]).
pub trait WorkTracking {
    /// Beads that are unassigned and whose dependencies are all done (status `Done` + merge recorded).
    fn ready(&self, project: &ProjectId) -> Result<Vec<ReadyBead>>;
    /// Whether adding the edge `bead → depends_on` would introduce a cycle (rejected at write time).
    fn would_cycle(&self, project: &ProjectId, bead: &BeadId, depends_on: &BeadId) -> Result<bool>;
    /// A bead's direct dependencies (the beads it depends on).
    fn dependencies(&self, bead: &BeadId) -> Result<Vec<BeadId>>;
}

/// Whether adding `bead → depends_on` would close a cycle: a self-edge, or `depends_on` can already
/// reach `bead` along existing edges (so `bead` would then depend on something that depends on it).
pub fn would_cycle(conn: &Connection, project: &str, bead: &str, depends_on: &str) -> Result<bool> {
    if bead == depends_on {
        return Ok(true);
    }
    // BFS from `depends_on` over edges (x → y means x depends on y); a cycle exists iff we reach `bead`.
    let mut seen: HashSet<String> = HashSet::new();
    let mut frontier = vec![depends_on.to_owned()];
    while let Some(node) = frontier.pop() {
        if node == bead {
            return Ok(true);
        }
        if !seen.insert(node.clone()) {
            continue;
        }
        let mut stmt = conn.prepare(
            "SELECT depends_on FROM bead_dependency WHERE project_id = ?1 AND bead_id = ?2",
        )?;
        let next: Vec<String> = stmt
            .query_map(params![project, node], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<_, _>>()?;
        frontier.extend(next);
    }
    Ok(false)
}

/// The `ready` set: `assignee IS NULL` and every dependency is done (`status = Done` **and**
/// `merged_sha IS NOT NULL`, per the git-topology cross-system "done" definition).
pub fn ready(conn: &Connection, project: &str) -> Result<Vec<ReadyBead>> {
    let done = enc(&orc_protocol::domain::DomainStatusKind::Done)?;
    let mut stmt = conn.prepare(
        "SELECT b.id, b.goal_id, b.title FROM bead b
         WHERE b.project_id = ?1 AND b.assignee IS NULL
           AND NOT EXISTS (
             SELECT 1 FROM bead_dependency d
             JOIN bead dep ON dep.id = d.depends_on
             WHERE d.bead_id = b.id AND NOT (dep.status = ?2 AND dep.merged_sha IS NOT NULL)
           )
         ORDER BY b.id",
    )?;
    let rows = stmt
        .query_map(params![project, done], |r| {
            Ok(ReadyBead {
                id: BeadId::new(r.get::<_, String>(0)?),
                goal: GoalId::new(r.get::<_, String>(1)?),
                title: r.get::<_, String>(2)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(rows)
}

/// Record that a bead's branch has been ff-merged (the second half of the cross-system "done"
/// definition: status `Done` **and** a merge recorded). Called by the git-topology merge path.
pub fn record_bead_merged(conn: &Connection, bead: &str, sha: &str) -> Result<()> {
    conn.execute(
        "UPDATE bead SET merged_sha = ?2 WHERE id = ?1",
        params![bead, sha],
    )?;
    Ok(())
}

impl WorkTracking for Db {
    fn ready(&self, project: &ProjectId) -> Result<Vec<ReadyBead>> {
        ready(&self.conn, project.as_str())
    }
    fn would_cycle(&self, project: &ProjectId, bead: &BeadId, depends_on: &BeadId) -> Result<bool> {
        would_cycle(
            &self.conn,
            project.as_str(),
            bead.as_str(),
            depends_on.as_str(),
        )
    }
    fn dependencies(&self, bead: &BeadId) -> Result<Vec<BeadId>> {
        let mut stmt = self.conn.prepare(
            "SELECT depends_on FROM bead_dependency WHERE bead_id = ?1 ORDER BY depends_on",
        )?;
        let rows = stmt
            .query_map([bead.as_str()], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows.into_iter().map(BeadId::new).collect())
    }
}
