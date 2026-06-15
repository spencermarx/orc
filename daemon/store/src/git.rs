//! Git **branch topology** against real git + the **reconcilable cross-system merge**.
//!
//! A goal has a branch off the project's main branch; each bead branches off the **goal branch** and
//! runs in its own **worktree**. An approved bead **fast-forward-merges** into the goal branch;
//! merges into a given goal branch are **serialized** (a per-goal-branch lock) so concurrent approvals
//! cannot corrupt it. The ff-merge **fails fast** (never force) on divergence; **rebase** and
//! **conflict detection** are callable primitives (the *decision* to rebase + the conflict-resolver
//! agent are Phase-3 orchestration).
//!
//! A merge spans two non-atomic systems (git + SQLite), so it is **two-phase, reconcilable**: the
//! store records a `merging` intent (carrying the expected post-merge sha) **before** the git op; the
//! git op runs; a second write records `merged` keyed on the resulting commit sha. The **boot
//! reconcile** re-derives merge state by comparing the recorded sha against the goal branch and
//! completes or rolls forward any merge interrupted by a crash — the read model never diverges from
//! git. The system **never merges to main** unasked (there is no such API).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use rusqlite::{params, OptionalExtension};
use thiserror::Error;

use orc_engine::{GitOp, MergeAttempt};
use orc_protocol::domain::{BeadId, BeadProvision, GoalId, ProjectId};

use crate::model::RepoLocation;
use crate::{ids, model, work, Db, Result, StoreError};

#[derive(Debug, Error)]
pub enum GitError {
    #[error("git {cmd} failed: {stderr}")]
    Command { cmd: String, stderr: String },
    /// The bead branch is not a fast-forward of the goal branch (diverged) — never force-merged.
    #[error("not a fast-forward: {bead} cannot ff-merge into {goal}")]
    NotFastForward { goal: String, bead: String },
    /// A true content conflict exists between the branches (surfaced; resolved by the Phase-3 agent).
    #[error("conflict between {goal} and {bead}")]
    Conflict { goal: String, bead: String },
    #[error("git io: {0}")]
    Io(String),
}

/// The outcome of a fast-forward merge attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeOutcome {
    /// The goal branch fast-forwarded to this sha.
    Merged { sha: String },
    /// The bead was already contained in the goal branch (no-op); the goal tip is this sha.
    AlreadyMerged { sha: String },
}

impl MergeOutcome {
    /// The resulting goal-branch sha either way.
    pub fn sha(&self) -> &str {
        match self {
            MergeOutcome::Merged { sha } | MergeOutcome::AlreadyMerged { sha } => sha,
        }
    }
}

/// Real-git topology operations over one repository. Merges to a goal branch are serialized by a
/// per-branch lock, so it is safe to share (`Arc<GitTopology>`) across concurrent approvers.
pub struct GitTopology {
    repo: PathBuf,
    merge_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl GitTopology {
    /// Open the topology over a real git repository at `repo`.
    pub fn open(repo: &Path) -> Self {
        Self {
            repo: repo.to_path_buf(),
            merge_locks: Mutex::new(HashMap::new()),
        }
    }

    fn git(&self, args: &[&str]) -> std::result::Result<String, GitError> {
        let out = Command::new("git")
            .args(args)
            .current_dir(&self.repo)
            .output()
            .map_err(|e| GitError::Io(e.to_string()))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        } else {
            Err(GitError::Command {
                cmd: args.join(" "),
                stderr: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
            })
        }
    }

    /// Create a goal branch off `base` (the project's main/default branch). `naming_guidance` is the
    /// routed `branching` NL hook (verbatim, unparsed): when present it is recorded as the branch's
    /// **description** (`branch.<name>.description`) — the naming seam's delivery of the hook, read
    /// back via `goal_branch_description` (a future naming agent consumes it; never dropped).
    pub fn create_goal_branch(
        &self,
        goal_branch: &str,
        base: &str,
        naming_guidance: Option<&str>,
    ) -> std::result::Result<(), GitError> {
        self.git(&["branch", goal_branch, base])?;
        if let Some(guidance) = naming_guidance {
            self.git(&[
                "config",
                &format!("branch.{goal_branch}.description"),
                guidance,
            ])?;
        }
        Ok(())
    }

    /// A goal branch's recorded description (the delivered `branching` naming guidance), or `None`.
    pub fn goal_branch_description(
        &self,
        goal_branch: &str,
    ) -> std::result::Result<Option<String>, GitError> {
        match self.git(&["config", &format!("branch.{goal_branch}.description")]) {
            Ok(desc) if !desc.trim().is_empty() => Ok(Some(desc.trim().to_owned())),
            // `git config` exits non-zero when the key is unset — that is "no description", not an error.
            _ => Ok(None),
        }
    }

    /// Create a bead branch off the goal branch in its own dedicated worktree.
    pub fn create_bead_worktree(
        &self,
        bead_branch: &str,
        goal_branch: &str,
        worktree: &Path,
    ) -> std::result::Result<(), GitError> {
        self.git(&[
            "worktree",
            "add",
            "-b",
            bead_branch,
            &worktree.to_string_lossy(),
            goal_branch,
        ])
        .map(|_| ())
    }

    /// The current tip sha of a branch.
    pub fn branch_tip(&self, branch: &str) -> std::result::Result<String, GitError> {
        self.git(&["rev-parse", branch])
    }

    /// Whether `a` is an ancestor of `b` (`git merge-base --is-ancestor`, exit 0 = yes).
    pub fn is_ancestor(&self, a: &str, b: &str) -> std::result::Result<bool, GitError> {
        let out = Command::new("git")
            .args(["merge-base", "--is-ancestor", a, b])
            .current_dir(&self.repo)
            .output()
            .map_err(|e| GitError::Io(e.to_string()))?;
        match out.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(GitError::Command {
                cmd: format!("merge-base --is-ancestor {a} {b}"),
                stderr: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
            }),
        }
    }

    /// **Fast-forward** the goal branch to the bead branch's tip — never a force, never a non-ff. Fails
    /// fast (`NotFastForward`) on divergence; a no-op when the bead is already contained. The goal
    /// branch ref is updated without a checkout (it owns no working tree of its own).
    pub fn ff_merge(
        &self,
        goal_branch: &str,
        bead_branch: &str,
    ) -> std::result::Result<MergeOutcome, GitError> {
        let lock = self.merge_lock(goal_branch);
        let _guard = lock.lock().unwrap_or_else(|p| p.into_inner());
        let goal_tip = self.branch_tip(goal_branch)?;
        let bead_tip = self.branch_tip(bead_branch)?;
        if goal_tip == bead_tip || self.is_ancestor(&bead_tip, &goal_tip)? {
            // The bead is already in the goal branch.
            return Ok(MergeOutcome::AlreadyMerged { sha: goal_tip });
        }
        if !self.is_ancestor(&goal_tip, &bead_tip)? {
            // Diverged — not a fast-forward. Surface it; never force.
            return Err(GitError::NotFastForward {
                goal: goal_branch.to_owned(),
                bead: bead_branch.to_owned(),
            });
        }
        self.git(&[
            "update-ref",
            &format!("refs/heads/{goal_branch}"),
            &bead_tip,
            &goal_tip,
        ])?;
        Ok(MergeOutcome::Merged { sha: bead_tip })
    }

    /// Detect a true content conflict between merging the bead branch into the goal branch (a callable
    /// primitive; the *decision* to rebase or invoke the conflict-resolver is Phase-3 policy).
    pub fn detect_conflict(
        &self,
        goal_branch: &str,
        bead_branch: &str,
    ) -> std::result::Result<bool, GitError> {
        let out = Command::new("git")
            .args(["merge-tree", "--write-tree", goal_branch, bead_branch])
            .current_dir(&self.repo)
            .output()
            .map_err(|e| GitError::Io(e.to_string()))?;
        // `--write-tree` exits 0 on a clean merge, 1 when there are conflicts.
        match out.status.code() {
            Some(0) => Ok(false),
            Some(1) => Ok(true),
            _ => Err(GitError::Command {
                cmd: format!("merge-tree --write-tree {goal_branch} {bead_branch}"),
                stderr: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
            }),
        }
    }

    /// Rebase a diverged bead branch (checked out in `worktree`) onto the goal branch — a callable
    /// primitive. Aborts and surfaces a `Conflict` if the replay does not apply cleanly.
    pub fn rebase(&self, worktree: &Path, goal_branch: &str) -> std::result::Result<(), GitError> {
        let out = Command::new("git")
            .args(["rebase", goal_branch])
            .current_dir(worktree)
            .output()
            .map_err(|e| GitError::Io(e.to_string()))?;
        if out.status.success() {
            return Ok(());
        }
        // Abort the partial rebase so the worktree is left clean, then surface the conflict.
        let _ = Command::new("git")
            .args(["rebase", "--abort"])
            .current_dir(worktree)
            .output();
        Err(GitError::Conflict {
            goal: goal_branch.to_owned(),
            bead: worktree.to_string_lossy().into_owned(),
        })
    }

    fn merge_lock(&self, goal_branch: &str) -> Arc<Mutex<()>> {
        let mut locks = self.merge_locks.lock().unwrap_or_else(|p| p.into_inner());
        locks
            .entry(goal_branch.to_owned())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }
}

/// The deterministic bead identity rule — **the generator, never the authority**: branch
/// `orc/bead/<bead_id>` off the goal branch, worktree `<worktree_root>/<bead_id>`. Provisioning
/// resolves identity through this ONE helper and **records** it on the bead row in the same
/// transaction; every consumer afterwards (launch-cwd, ff-merge/rebase, the merge-intent journal,
/// reconcile) reads the record — so a later change to this rule (or to `worktree_root`) can never
/// diverge an in-flight bead from its git reality.
pub fn bead_identity(worktree_root: &Path, bead: &BeadId) -> BeadProvision {
    BeadProvision {
        branch: format!("orc/bead/{}", bead.as_str()),
        worktree: worktree_root
            .join(bead.as_str())
            .to_string_lossy()
            .into_owned(),
    }
}

/// A recorded merge intent (the cross-system journal row).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeIntent {
    pub id: String,
    pub project_id: String,
    pub bead_id: String,
    pub goal_branch: String,
    pub bead_branch: String,
    /// The goal-branch tip the ff-merge is expected to produce (the bead tip at intent time).
    pub expected_sha: String,
    pub state: String,
}

impl Db {
    /// A project's git location, keyed off the typed class discriminant — `None` for the system
    /// project (never git-executed) or an unknown id.
    pub fn project_git(&self, project: &ProjectId) -> Result<Option<RepoLocation>> {
        model::project_git(&self.conn, project.as_str())
    }

    /// A goal's recorded branch (set at `CreateGoal`).
    pub fn goal_branch(&self, goal: &GoalId) -> Result<Option<String>> {
        model::goal_branch(&self.conn, goal.as_str())
    }

    /// A bead's **recorded** branch/worktree identity (`None` = not-yet-provisioned).
    pub fn bead_provision(&self, bead: &BeadId) -> Result<Option<BeadProvision>> {
        model::bead_provision(&self.conn, bead.as_str())
    }

    /// Record a bead's resolved identity at provision time (the rule generated it; this record is
    /// authoritative from here on).
    pub fn record_bead_provisioned(
        &mut self,
        bead: &BeadId,
        provision: &BeadProvision,
    ) -> Result<()> {
        model::record_bead_provisioned(&self.conn, bead.as_str(), provision)
    }

    /// Record a `merging` intent (phase one of the reconcilable merge), returning its id.
    pub fn record_merging(
        &mut self,
        project: &ProjectId,
        bead: &BeadId,
        goal_branch: &str,
        bead_branch: &str,
        expected_sha: &str,
    ) -> Result<String> {
        let id = ids::mint();
        self.conn.execute(
            "INSERT INTO merge_intent
               (id, project_id, bead_id, goal_branch, bead_branch, expected_sha, state, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'merging', ?7)",
            params![
                id,
                project.as_str(),
                bead.as_str(),
                goal_branch,
                bead_branch,
                expected_sha,
                self.clock.now_ms()
            ],
        )?;
        Ok(id)
    }

    /// Record `merged` keyed on the resulting commit sha (phase two), and mark the bead's branch
    /// merged (the second half of the work-tracking "done" definition).
    pub fn record_merged(&mut self, intent_id: &str, bead: &BeadId, sha: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE merge_intent SET state = 'merged' WHERE id = ?1",
            [intent_id],
        )?;
        work::record_bead_merged(&tx, bead.as_str(), sha)?;
        tx.commit()?;
        Ok(())
    }

    /// Drop a `merging` intent that never happened (e.g. a fail-fast non-ff/conflict) so no dangling
    /// intent is left for the boot reconcile to roll forward.
    pub fn drop_merging(&mut self, intent_id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM merge_intent WHERE id = ?1", [intent_id])?;
        Ok(())
    }

    /// The interrupted (`merging`) intents — the set the boot reconcile completes or rolls forward.
    pub fn pending_merges(&self) -> Result<Vec<MergeIntent>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, bead_id, goal_branch, bead_branch, expected_sha, state
             FROM merge_intent WHERE state = 'merging' ORDER BY created_at",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(MergeIntent {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    bead_id: r.get(2)?,
                    goal_branch: r.get(3)?,
                    bead_branch: r.get(4)?,
                    expected_sha: r.get(5)?,
                    state: r.get(6)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(rows)
    }

    /// The recorded state of a merge intent (for tests/inspection).
    pub fn merge_state(&self, intent_id: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT state FROM merge_intent WHERE id = ?1",
                [intent_id],
                |r| r.get::<_, String>(0),
            )
            .optional()?)
    }
}

/// The reconcilable fast-forward merge: record `merging` → git ff-merge → record `merged` keyed on the
/// resulting sha. A fail-fast (non-ff/conflict) drops the intent and surfaces the error; an
/// already-merged bead still records the merge so the work-tracking "done" definition holds.
pub fn reconcilable_ff_merge(
    db: &mut Db,
    git: &GitTopology,
    project: &ProjectId,
    goal_branch: &str,
    bead_branch: &str,
    bead: &BeadId,
) -> Result<MergeOutcome> {
    let expected = git.branch_tip(bead_branch)?;
    let intent = db.record_merging(project, bead, goal_branch, bead_branch, &expected)?;
    match git.ff_merge(goal_branch, bead_branch) {
        Ok(outcome) => {
            db.record_merged(&intent, bead, outcome.sha())?;
            Ok(outcome)
        }
        Err(e) => {
            // The merge did not happen — leave no dangling intent for the reconcile to roll forward.
            db.drop_merging(&intent)?;
            Err(e.into())
        }
    }
}

/// The fold-facing feedback of an executed git op — the shell maps it onto `EngineEvent::Merge`/
/// `Rebased` (stamping `now_ms` at the edge). Provisioning ops produce no feedback (their outcome
/// is the recorded identity).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitFeedback {
    /// The fold-facing outcome of an approved bead's ff-merge attempt.
    Merge { bead: BeadId, outcome: MergeAttempt },
    /// The outcome of a rebase (`ok = false` ⇒ it conflicted; the worktree was left clean).
    Rebased { bead: BeadId, ok: bool },
}

/// Execute one engine-emitted [`GitOp`] against the **real** project repository. Exhaustive over
/// the op union (no catch-all):
///
/// - **`CreateGoalBranch`** — the goal's recorded branch off the project's `default_branch`
///   (idempotent: an already-existing branch is a no-op, so a crash-window replay rolls forward).
/// - **`CreateBeadWorktree`** — resolved through the ONE [`bead_identity`] rule, executed, and
///   **recorded on the bead row** (the same transaction as the provision outcome); a bead with a
///   record is already provisioned (the record is authoritative, the rule never re-consulted), and
///   a crash between the git op and the record rolls forward by re-recording the existing
///   branch+worktree.
/// - **`FfMerge`** — reads the **recorded** branch (merge-before-provision is a typed rejection,
///   never a git invocation), runs the reconcilable two-phase merge, and classifies a non-ff via
///   `detect_conflict` into the fold's `Diverged { conflict }` decision input.
/// - **`Rebase`** — rebases the **recorded** worktree onto the goal branch (`ok = false` on a
///   conflict; the primitive aborts the partial rebase so the worktree stays clean).
pub fn execute_git_op(
    db: &mut Db,
    git: &GitTopology,
    loc: &RepoLocation,
    op: &GitOp,
) -> Result<Option<GitFeedback>> {
    match op {
        GitOp::CreateGoalBranch {
            goal, branching, ..
        } => {
            let branch = require_goal_branch(db, goal)?;
            if git.branch_tip(&branch).is_ok() {
                return Ok(None); // already provisioned (crash-window replay / idempotent re-entry)
            }
            git.create_goal_branch(&branch, &loc.default_branch, branching.as_deref())?;
            Ok(None)
        }
        GitOp::CreateBeadWorktree { goal, bead, .. } => {
            if db.bead_provision(bead)?.is_some() {
                return Ok(None); // the record is authoritative: already provisioned
            }
            let goal_branch = require_goal_branch(db, goal)?;
            let identity = bead_identity(&loc.worktree_root, bead);
            let worktree = PathBuf::from(&identity.worktree);
            std::fs::create_dir_all(&loc.worktree_root)
                .map_err(|e| StoreError::Git(GitError::Io(e.to_string())))?;
            match git.create_bead_worktree(&identity.branch, &goal_branch, &worktree) {
                Ok(()) => {}
                // Roll forward a crash between the git op and the record: the branch + worktree
                // already exist from the interrupted provision — record reality.
                Err(e) => {
                    let already = git.branch_tip(&identity.branch).is_ok() && worktree.is_dir();
                    if !already {
                        return Err(e.into());
                    }
                }
            }
            db.record_bead_provisioned(bead, &identity)?;
            Ok(None)
        }
        GitOp::FfMerge {
            project,
            goal,
            bead,
        } => {
            let provision = require_provision(db, bead)?;
            let goal_branch = require_goal_branch(db, goal)?;
            match reconcilable_ff_merge(db, git, project, &goal_branch, &provision.branch, bead) {
                Ok(_outcome) => Ok(Some(GitFeedback::Merge {
                    bead: bead.clone(),
                    outcome: MergeAttempt::Merged,
                })),
                // Not a fast-forward: classify the divergence for the fold's decision (a clean
                // divergence rebases; a true content conflict spawns the resolver agent).
                Err(StoreError::Git(GitError::NotFastForward { .. })) => {
                    let conflict = git.detect_conflict(&goal_branch, &provision.branch)?;
                    Ok(Some(GitFeedback::Merge {
                        bead: bead.clone(),
                        outcome: MergeAttempt::Diverged { conflict },
                    }))
                }
                Err(StoreError::Git(GitError::Conflict { .. })) => Ok(Some(GitFeedback::Merge {
                    bead: bead.clone(),
                    outcome: MergeAttempt::Diverged { conflict: true },
                })),
                Err(e) => Err(e),
            }
        }
        GitOp::Rebase { goal, bead, .. } => {
            let provision = require_provision(db, bead)?;
            let goal_branch = require_goal_branch(db, goal)?;
            match git.rebase(Path::new(&provision.worktree), &goal_branch) {
                Ok(()) => Ok(Some(GitFeedback::Rebased {
                    bead: bead.clone(),
                    ok: true,
                })),
                Err(GitError::Conflict { .. }) => Ok(Some(GitFeedback::Rebased {
                    bead: bead.clone(),
                    ok: false,
                })),
                Err(e) => Err(e.into()),
            }
        }
    }
}

/// The goal's recorded branch — a git op against an unknown goal is a typed rejection.
fn require_goal_branch(db: &Db, goal: &GoalId) -> Result<String> {
    db.goal_branch(goal)?
        .ok_or_else(|| StoreError::Rejected(format!("goal {goal} has no recorded branch")))
}

/// The bead's **recorded** identity — merge/rebase-before-provision is a typed rejection, never a
/// recomputation from the rule (`NULL` = not-yet-provisioned).
fn require_provision(db: &Db, bead: &BeadId) -> Result<BeadProvision> {
    db.bead_provision(bead)?.ok_or_else(|| {
        StoreError::Rejected(format!(
            "bead {bead} is not provisioned (no recorded identity)"
        ))
    })
}

/// **Boot reconcile**: for each interrupted `merging` intent, compare the recorded `expected_sha`
/// against the goal branch. If the goal already contains it, the git ff-merge succeeded before the
/// crash → complete the `merged` record. Otherwise roll forward by re-running the ff-merge. The read
/// model is left consistent with git — no re-merge, no lost merge. Returns the number reconciled.
pub fn reconcile_merges(db: &mut Db, git: &GitTopology) -> Result<usize> {
    let pending = db.pending_merges()?;
    let mut reconciled = 0;
    for intent in pending {
        let bead = BeadId::new(intent.bead_id.clone());
        let goal_tip = git.branch_tip(&intent.goal_branch)?;
        // The interrupted git op already landed iff the goal contains the expected sha.
        let landed =
            goal_tip == intent.expected_sha || git.is_ancestor(&intent.expected_sha, &goal_tip)?;
        if landed {
            db.record_merged(&intent.id, &bead, &intent.expected_sha)?;
            reconciled += 1;
        } else if let Ok(outcome) = git.ff_merge(&intent.goal_branch, &intent.bead_branch) {
            // Roll forward: re-run the ff-merge that was interrupted before the git op ran.
            db.record_merged(&intent.id, &bead, outcome.sha())?;
            reconciled += 1;
        }
        // Else the branch can no longer ff (goal moved on): leave the intent for a human/Phase-3.
    }
    Ok(reconciled)
}
