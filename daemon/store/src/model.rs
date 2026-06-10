//! The normalized **write model** (the system of record), materialized from the activity events in
//! the same command transaction. Conditions (their own authoritative table + the Inbox projection)
//! live in [`crate::condition`]; this module owns the entity hierarchy + the authoritative
//! **review-round counter** on `bead_review`.
//!
//! The write model is persisted directly (it is *not* rebuilt from the log — only read projections
//! are). Each mutation derives deterministically from one typed [`EventKind`], so "the command writes a
//! row and an event in one transaction" holds.

use rusqlite::{params, Connection, OptionalExtension};

use orc_protocol::domain::{
    AutonomyPosture, BeadId, BeadView, DomainStatusKind, EntityRef, EventKind, GoalId, GoalView,
    LifecyclePhase, ProjectId, ProjectView, RunId, RunState, WorkspaceId,
};

use crate::enc::{dec, enc};
use crate::Result;

/// Materialize the write-model row(s) implied by one activity event, within the caller's transaction.
/// Exhaustive over [`EventKind`] (no catch-all): condition + agent-liveness events carry no entity-row
/// mutation here (conditions are handled by [`crate::condition`]; the run→entity binding by the seam).
pub fn apply_event(tx: &Connection, project: &ProjectId, event: &EventKind) -> Result<()> {
    match event {
        EventKind::ProjectCreated {
            project: p,
            workspace,
            name,
            autonomy,
        } => {
            tx.execute(
                "INSERT INTO project (id, workspace, name, autonomy) VALUES (?1, ?2, ?3, ?4)",
                params![p.as_str(), workspace.as_str(), name, enc(autonomy)?],
            )?;
        }
        EventKind::GoalCreated {
            goal,
            project: p,
            name,
            branch,
            phase,
        } => {
            tx.execute(
                "INSERT INTO goal (id, project_id, name, branch, phase) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![goal.as_str(), p.as_str(), name, branch, enc(phase)?],
            )?;
        }
        EventKind::BeadCreated {
            bead,
            goal,
            project: p,
            title,
        } => {
            tx.execute(
                "INSERT INTO bead (id, project_id, goal_id, title, status, assignee, merged_sha)
                 VALUES (?1, ?2, ?3, ?4, ?5, NULL, NULL)",
                params![
                    bead.as_str(),
                    p.as_str(),
                    goal.as_str(),
                    title,
                    enc(&DomainStatusKind::Pending)?
                ],
            )?;
            // The authoritative review row is born with the work item (round 0, pending/idle).
            tx.execute(
                "INSERT INTO bead_review (bead_id, project_id, round, domain_status, run_state)
                 VALUES (?1, ?2, 0, ?3, ?4)",
                params![
                    bead.as_str(),
                    p.as_str(),
                    enc(&DomainStatusKind::Pending)?,
                    enc(&RunState::Idle)?
                ],
            )?;
        }
        EventKind::GoalPhaseSet { goal, phase } => {
            tx.execute(
                "UPDATE goal SET phase = ?2 WHERE id = ?1",
                params![goal.as_str(), enc(phase)?],
            )?;
        }
        EventKind::BeadDependencyAdded { bead, depends_on } => {
            tx.execute(
                "INSERT INTO bead_dependency (project_id, bead_id, depends_on) VALUES (?1, ?2, ?3)",
                params![project.as_str(), bead.as_str(), depends_on.as_str()],
            )?;
        }
        EventKind::BeadAssigned { bead, run } => {
            tx.execute(
                "UPDATE bead SET assignee = ?2 WHERE id = ?1",
                params![bead.as_str(), run.as_ref().map(|r| r.as_str())],
            )?;
        }
        EventKind::BeadStatusSet { bead, status } => {
            // Entering Reviewing from a non-Reviewing status is a new review round — the authoritative
            // counter the §25 safety net reads (never recomputed from a projection).
            if matches!(status, DomainStatusKind::Reviewing) {
                let old: Option<String> = tx
                    .query_row(
                        "SELECT status FROM bead WHERE id = ?1",
                        [bead.as_str()],
                        |r| r.get(0),
                    )
                    .optional()?;
                let was_reviewing = matches!(
                    old.as_deref().map(dec::<DomainStatusKind>),
                    Some(Ok(DomainStatusKind::Reviewing))
                );
                if !was_reviewing {
                    tx.execute(
                        "UPDATE bead_review SET round = round + 1 WHERE bead_id = ?1",
                        [bead.as_str()],
                    )?;
                }
            }
            tx.execute(
                "UPDATE bead SET status = ?2 WHERE id = ?1",
                params![bead.as_str(), enc(status)?],
            )?;
            tx.execute(
                "UPDATE bead_review SET domain_status = ?2 WHERE bead_id = ?1",
                params![bead.as_str(), enc(status)?],
            )?;
        }
        // Conditions own their authoritative table + the Inbox projection (crate::condition).
        EventKind::ConditionEmitted { .. } | EventKind::ConditionResolved { .. } => {}
        // Agent-liveness/spawn events carry no entity-row mutation here; the run→entity binding is the
        // seam's job, and the authoritative bead run_state is updated by the liveness path.
        EventKind::DaemonReady { .. }
        | EventKind::AgentSpawned { .. }
        | EventKind::AgentOutput { .. }
        | EventKind::AgentRunStateChanged { .. }
        | EventKind::AgentAwaitingInput { .. }
        | EventKind::AgentRespawned { .. }
        | EventKind::AgentReaped { .. } => {}
    }
    Ok(())
}

/// The authoritative review-round counter for a bead (read from its column, never a projection).
pub fn review_round(conn: &Connection, bead: &str) -> Result<Option<u32>> {
    Ok(conn
        .query_row(
            "SELECT round FROM bead_review WHERE bead_id = ?1",
            [bead],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
        .map(|r| r as u32))
}

/// Set the authoritative liveness on a bead's review row — driven by the run inhabiting it.
pub fn set_bead_run_state(conn: &Connection, bead: &str, run_state: RunState) -> Result<()> {
    conn.execute(
        "UPDATE bead_review SET run_state = ?2 WHERE bead_id = ?1",
        params![bead, enc(&run_state)?],
    )?;
    Ok(())
}

// ── Read-model views (the served `Query` snapshots) ─────────────────────────────────────────────────

/// Every project (read-model snapshot).
pub fn projects(conn: &Connection) -> Result<Vec<ProjectView>> {
    let mut stmt = conn.prepare("SELECT id, workspace, name, autonomy FROM project ORDER BY id")?;
    let rows: Vec<(String, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<std::result::Result<_, _>>()?;
    rows.into_iter()
        .map(|(id, ws, name, autonomy)| {
            Ok(ProjectView {
                id: ProjectId::new(id),
                workspace: WorkspaceId::new(ws),
                name,
                autonomy: dec::<AutonomyPosture>(&autonomy)?,
            })
        })
        .collect()
}

/// A project's goals (read-model snapshot).
pub fn goals(conn: &Connection, project: &str) -> Result<Vec<GoalView>> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, name, branch, phase FROM goal WHERE project_id = ?1 ORDER BY id",
    )?;
    let rows: Vec<(String, String, String, String, String)> = stmt
        .query_map([project], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<std::result::Result<_, _>>()?;
    rows.into_iter()
        .map(|(id, p, name, branch, phase)| {
            Ok(GoalView {
                id: GoalId::new(id),
                project: ProjectId::new(p),
                name,
                branch,
                phase: dec::<LifecyclePhase>(&phase)?,
            })
        })
        .collect()
}

/// A goal's beads (read-model snapshot, carrying status/assignee/merge state).
pub fn beads(conn: &Connection, goal: &str) -> Result<Vec<BeadView>> {
    let mut stmt = conn.prepare(
        "SELECT id, goal_id, project_id, title, status, assignee, merged_sha
         FROM bead WHERE goal_id = ?1 ORDER BY id",
    )?;
    let rows = stmt
        .query_map([goal], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(id, g, p, title, status, assignee, merged)| {
            Ok(BeadView {
                id: BeadId::new(id),
                goal: GoalId::new(g),
                project: ProjectId::new(p),
                title,
                status: dec::<DomainStatusKind>(&status)?,
                assignee: assignee.map(RunId::new),
                merged: merged.is_some(),
            })
        })
        .collect()
}

/// Resolve the project a write target belongs to (for scoping a run→entity binding's project_id).
pub fn project_of(conn: &Connection, entity: &EntityRef) -> Result<Option<String>> {
    let q = |sql: &str, id: &str| -> Result<Option<String>> {
        Ok(conn
            .query_row(sql, [id], |r| r.get::<_, String>(0))
            .optional()?)
    };
    Ok(match entity {
        EntityRef::Project(id) => Some(id.to_string()),
        EntityRef::Goal(id) => q("SELECT project_id FROM goal WHERE id = ?1", id.as_str())?,
        EntityRef::Bead(id) => q("SELECT project_id FROM bead WHERE id = ?1", id.as_str())?,
        // A workspace-level run anchors to the system project for activity scoping.
        EntityRef::Workspace(_) => Some(crate::SYSTEM_PROJECT_ID.to_owned()),
    })
}
