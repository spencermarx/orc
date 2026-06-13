//! The normalized **write model** (the system of record), materialized from the activity events in
//! the same command transaction. Conditions (their own authoritative table + the Inbox projection)
//! live in [`crate::condition`]; this module owns the entity hierarchy + the authoritative
//! **review-round counter** on `bead_review`.
//!
//! The write model is persisted directly (it is *not* rebuilt from the log — only read projections
//! are). Each mutation derives deterministically from one typed [`EventKind`], so "the command writes a
//! row and an event in one transaction" holds.

use std::path::PathBuf;

use rusqlite::{params, Connection, OptionalExtension};

use orc_protocol::domain::{
    AutonomyPosture, BeadId, BeadProvision, BeadView, DomainStatusKind, EntityRef, EventKind,
    GoalId, GoalView, LifecyclePhase, ProjectId, ProjectKind, ProjectView, RunId, RunState,
    WorkspaceId,
};

use crate::enc::{dec, enc};
use crate::{Result, StoreError};

/// Materialize the write-model row(s) implied by one activity event, within the caller's transaction.
/// Exhaustive over [`EventKind`] (no catch-all): condition + agent-liveness events carry no entity-row
/// mutation here (conditions are handled by [`crate::condition`]; the run→entity binding by the seam).
pub fn apply_event(tx: &Connection, project: &ProjectId, event: &EventKind) -> Result<()> {
    match event {
        EventKind::ProjectCreated {
            project: p,
            workspace,
            name,
            repo_path,
            worktree_root,
            default_branch,
        } => {
            // A created project is always the typed 'real' class (the system project is seeded).
            // The autonomy column starts at the documented default; it is a PROJECTION of resolved
            // config — the loader's `ProjectConfigResolved` (following creation in the total order)
            // updates it in the same transaction as its activity append.
            tx.execute(
                "INSERT INTO project
                   (id, workspace, name, autonomy, kind, repo_path, worktree_root, default_branch)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    p.as_str(),
                    workspace.as_str(),
                    name,
                    enc(&AutonomyPosture::Interactive)?,
                    enc(&ProjectKind::Real)?,
                    repo_path,
                    worktree_root,
                    default_branch
                ],
            )?;
        }
        EventKind::ProjectConfigResolved {
            project: p,
            posture,
        } => {
            // The one home for posture: the column mirrors the resolved config, updated in the SAME
            // transaction as the resolution's activity append (an honest materialized projection).
            tx.execute(
                "UPDATE project SET autonomy = ?2 WHERE id = ?1",
                params![p.as_str(), enc(posture)?],
            )?;
        }
        EventKind::GoalCreated {
            goal,
            project: p,
            name,
            branch,
            phase,
            involve,
        } => {
            tx.execute(
                "INSERT INTO goal
                   (id, project_id, name, branch, phase,
                    involve_plan, involve_goal_review, involve_delivery)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    goal.as_str(),
                    p.as_str(),
                    name,
                    branch,
                    enc(phase)?,
                    involve.plan.as_ref().map(enc).transpose()?,
                    involve.goal_review.as_ref().map(enc).transpose()?,
                    involve.delivery.as_ref().map(enc).transpose()?
                ],
            )?;
            // The authoritative goal-review round is born with the goal (round 0) — the goal-tier
            // analog of `bead_review`, incremented on the non-Review → Review transition below.
            tx.execute(
                "INSERT INTO goal_review (goal_id, project_id, round) VALUES (?1, ?2, 0)",
                params![goal.as_str(), p.as_str()],
            )?;
        }
        EventKind::BeadCreated {
            bead,
            goal,
            project: p,
            title,
            description,
            acceptance_criteria,
        } => {
            tx.execute(
                "INSERT INTO bead
                   (id, project_id, goal_id, title, description, acceptance_criteria,
                    status, assignee, merged_sha, branch, worktree)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, NULL, NULL, NULL)",
                params![
                    bead.as_str(),
                    p.as_str(),
                    goal.as_str(),
                    title,
                    description,
                    acceptance_criteria,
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
            // Entering Review from a non-Review phase is a new goal-review round — the authoritative
            // goal-tier counter (the goal reviewer's verdict binds to it), mirroring the bead rule
            // for `bead_review` exactly.
            if matches!(phase, LifecyclePhase::Review) {
                let old: Option<String> = tx
                    .query_row(
                        "SELECT phase FROM goal WHERE id = ?1",
                        [goal.as_str()],
                        |r| r.get(0),
                    )
                    .optional()?;
                let was_review = matches!(
                    old.as_deref().map(dec::<LifecyclePhase>),
                    Some(Ok(LifecyclePhase::Review))
                );
                if !was_review {
                    tx.execute(
                        "UPDATE goal_review SET round = round + 1 WHERE goal_id = ?1",
                        [goal.as_str()],
                    )?;
                }
            }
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
        // Conditions own their authoritative table + the Inbox projection (crate::condition);
        // withheld gates own their authoritative table (managed by the seam, like conditions).
        EventKind::ConditionEmitted { .. }
        | EventKind::ConditionResolved { .. }
        | EventKind::GateWithheld { .. }
        | EventKind::GateReleased { .. } => {}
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

/// The authoritative goal-review-round counter for a goal (the goal-tier analog of
/// [`review_round`] — the round a goal reviewer's verdict binds to; never a projection).
pub fn goal_review_round(conn: &Connection, goal: &str) -> Result<Option<u32>> {
    Ok(conn
        .query_row(
            "SELECT round FROM goal_review WHERE goal_id = ?1",
            [goal],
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
    let mut stmt = conn.prepare(
        "SELECT id, workspace, name, autonomy, kind, repo_path, worktree_root, default_branch
         FROM project ORDER BY id",
    )?;
    #[allow(clippy::type_complexity)]
    let rows: Vec<(
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        String,
    )> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })?
        .collect::<std::result::Result<_, _>>()?;
    rows.into_iter()
        .map(
            |(id, ws, name, autonomy, kind, repo_path, worktree_root, default_branch)| {
                Ok(ProjectView {
                    id: ProjectId::new(id),
                    workspace: WorkspaceId::new(ws),
                    name,
                    autonomy: dec::<AutonomyPosture>(&autonomy)?,
                    kind: dec::<ProjectKind>(&kind)?,
                    repo_path,
                    worktree_root,
                    default_branch,
                })
            },
        )
        .collect()
}

/// A project's git location, keyed off the **typed class discriminant**: `None` for the system
/// project (never orchestrated, never git-executed) or an unknown id; a `real` project's location
/// is total by the schema CHECK (a NULL there is a typed integrity error, never a silent default).
pub fn project_git(conn: &Connection, project: &str) -> Result<Option<RepoLocation>> {
    let row: Option<(String, Option<String>, Option<String>, String)> = conn
        .query_row(
            "SELECT kind, repo_path, worktree_root, default_branch FROM project WHERE id = ?1",
            [project],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((kind, repo_path, worktree_root, default_branch)) = row else {
        return Ok(None);
    };
    match dec::<ProjectKind>(&kind)? {
        ProjectKind::System => Ok(None),
        ProjectKind::Real => match (repo_path, worktree_root) {
            (Some(repo), Some(root)) => Ok(Some(RepoLocation {
                repo_path: PathBuf::from(repo),
                worktree_root: PathBuf::from(root),
                default_branch,
            })),
            _ => Err(StoreError::Rejected(format!(
                "real project {project} has no repo location (schema CHECK violated)"
            ))),
        },
    }
}

/// A real project's persisted repository location (the input `apply_git` builds its topology from).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoLocation {
    pub repo_path: PathBuf,
    pub worktree_root: PathBuf,
    pub default_branch: String,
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

/// A goal's beads (read-model snapshot, carrying detail/status/assignee/provision/merge state).
pub fn beads(conn: &Connection, goal: &str) -> Result<Vec<BeadView>> {
    let mut stmt = conn.prepare(
        "SELECT id, goal_id, project_id, title, description, acceptance_criteria,
                status, assignee, merged_sha, branch, worktree
         FROM bead WHERE goal_id = ?1 ORDER BY id",
    )?;
    #[allow(clippy::type_complexity)]
    let rows: Vec<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    )> = stmt
        .query_map([goal], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(
            |(id, g, p, title, description, acceptance, status, assignee, merged, branch, wt)| {
                Ok(BeadView {
                    id: BeadId::new(id),
                    goal: GoalId::new(g),
                    project: ProjectId::new(p),
                    title,
                    description,
                    acceptance_criteria: acceptance,
                    status: dec::<DomainStatusKind>(&status)?,
                    assignee: assignee.map(RunId::new),
                    provision: provision_from_columns(branch, wt),
                    merged: merged.is_some(),
                })
            },
        )
        .collect()
}

/// Assemble the typed provision record from its column pair — recorded **together** at provision
/// time, so a half-present pair is unrepresentable on the write path (`None` = not yet provisioned).
fn provision_from_columns(
    branch: Option<String>,
    worktree: Option<String>,
) -> Option<BeadProvision> {
    match (branch, worktree) {
        (Some(branch), Some(worktree)) => Some(BeadProvision { branch, worktree }),
        _ => None,
    }
}

/// A bead's **recorded** branch/worktree identity (`None` = not-yet-provisioned). Every consumer
/// after provisioning (launch-cwd, ff-merge/rebase, the merge-intent journal, reconcile) reads this
/// record — never recomputes from the rule or `worktree_root`.
pub fn bead_provision(conn: &Connection, bead: &str) -> Result<Option<BeadProvision>> {
    let row: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT branch, worktree FROM bead WHERE id = ?1",
            [bead],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(row.and_then(|(b, w)| provision_from_columns(b, w)))
}

/// Record a bead's resolved branch/worktree at provision time (one transaction — the same write
/// that journals the provisioning git-op's outcome). The rule generated it; this record is
/// authoritative from here on.
pub fn record_bead_provisioned(
    conn: &Connection,
    bead: &str,
    provision: &BeadProvision,
) -> Result<()> {
    conn.execute(
        "UPDATE bead SET branch = ?2, worktree = ?3 WHERE id = ?1",
        params![bead, provision.branch, provision.worktree],
    )?;
    Ok(())
}

/// The goal's recorded branch (set at `CreateGoal` — the base bead branches fork from).
pub fn goal_branch(conn: &Connection, goal: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT branch FROM goal WHERE id = ?1", [goal], |r| {
            r.get::<_, String>(0)
        })
        .optional()?)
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
