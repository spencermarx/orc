//! Integration tests for the git branch topology + the reconcilable cross-system merge (§4), against
//! **real git** in throwaway temp repos (no mocks). The store's merge journal is real SQLite.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use orc_protocol::domain::{
    AutonomyPosture, BeadId, EntityCommand, EventKind, GoalId, IdempotencyKey, LifecyclePhase,
    ProjectId, WorkspaceId,
};
use orc_store::{
    reconcilable_ff_merge, reconcile_merges, Db, FixedClock, GitError, GitTopology, MergeOutcome,
    WorkTracking, SYSTEM_WORKSPACE_ID,
};
use tempfile::TempDir;

/// A real git repo with `main` + one commit. Returns the dir (kept alive) and its path.
fn repo() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_path_buf();
    run(&path, &["init", "-q", "-b", "main"]);
    run(&path, &["config", "user.email", "t@orc.local"]);
    run(&path, &["config", "user.name", "orc"]);
    std::fs::write(path.join("README.md"), "x\n").unwrap();
    run(&path, &["add", "-A"]);
    commit(&path, "initial");
    (dir, path)
}

fn run(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn commit(dir: &Path, msg: &str) {
    Command::new("git")
        .args(["commit", "-q", "-m", msg])
        .current_dir(dir)
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
        .output()
        .unwrap();
}

fn db() -> Db {
    Db::open_in_memory_with_clock(Box::new(FixedClock::at(1))).unwrap()
}

fn make_project_goal_bead(db: &mut Db) -> (ProjectId, GoalId, BeadId) {
    let p = match &db
        .apply_command(
            &IdempotencyKey::new("p"),
            &EntityCommand::CreateProject {
                workspace: WorkspaceId::new(SYSTEM_WORKSPACE_ID),
                name: "p".into(),
                autonomy: AutonomyPosture::Yolo,
                repo_path: "/tmp/repo".into(),
                worktree_root: "/tmp/worktrees".into(),
                default_branch: None,
            },
        )
        .unwrap()
        .deltas[0]
        .event
    {
        EventKind::ProjectCreated { project, .. } => project.clone(),
        _ => unreachable!(),
    };
    let g = match &db
        .apply_command(
            &IdempotencyKey::new("g"),
            &EntityCommand::CreateGoal {
                project: p.clone(),
                name: "g".into(),
                branch: "goal/g".into(),
                phase: LifecyclePhase::Build,
                involve: Default::default(),
            },
        )
        .unwrap()
        .deltas[0]
        .event
    {
        EventKind::GoalCreated { goal, .. } => goal.clone(),
        _ => unreachable!(),
    };
    let b = match &db
        .apply_command(
            &IdempotencyKey::new("b"),
            &EntityCommand::CreateBead {
                project: p.clone(),
                goal: g.clone(),
                title: "b".into(),
                description: "build it".into(),
                acceptance_criteria: "it works".into(),
            },
        )
        .unwrap()
        .deltas[0]
        .event
    {
        EventKind::BeadCreated { bead, .. } => bead.clone(),
        _ => unreachable!(),
    };
    (p, g, b)
}

#[test]
fn a_bead_branches_off_the_goal_branch_in_its_own_worktree() {
    let (dir, path) = repo();
    let git = GitTopology::open(&path);
    git.create_goal_branch("goal/g", "main").unwrap();
    let wt = dir.path().join("wt-bead");
    git.create_bead_worktree("bead/1", "goal/g", &wt).unwrap();
    // The branch exists and the worktree is a real checkout off the goal branch.
    assert_eq!(
        git.branch_tip("bead/1").unwrap(),
        git.branch_tip("goal/g").unwrap()
    );
    assert!(
        wt.join("README.md").exists(),
        "a dedicated worktree was provisioned"
    );
}

#[test]
fn an_approved_bead_fast_forward_merges_into_the_goal_branch() {
    let (dir, path) = repo();
    let git = GitTopology::open(&path);
    git.create_goal_branch("goal/g", "main").unwrap();
    let wt = dir.path().join("wt-bead");
    git.create_bead_worktree("bead/1", "goal/g", &wt).unwrap();
    std::fs::write(wt.join("a.txt"), "a\n").unwrap();
    run(&wt, &["add", "-A"]);
    commit(&wt, "bead work");
    let bead_tip = git.branch_tip("bead/1").unwrap();

    let outcome = git.ff_merge("goal/g", "bead/1").unwrap();
    assert_eq!(
        outcome,
        MergeOutcome::Merged {
            sha: bead_tip.clone()
        }
    );
    assert_eq!(git.branch_tip("goal/g").unwrap(), bead_tip);
}

#[test]
fn concurrent_approved_beads_merge_one_at_a_time_consistently() {
    let (dir, path) = repo();
    let git = Arc::new(GitTopology::open(&path));
    git.create_goal_branch("goal/g", "main").unwrap();
    // Bead A off the goal; bead B stacked off A — both are fast-forwardable in sequence.
    let wta = dir.path().join("wt-a");
    git.create_bead_worktree("bead/a", "goal/g", &wta).unwrap();
    std::fs::write(wta.join("a.txt"), "a\n").unwrap();
    run(&wta, &["add", "-A"]);
    commit(&wta, "a");
    let wtb = dir.path().join("wt-b");
    git.create_bead_worktree("bead/b", "bead/a", &wtb).unwrap();
    std::fs::write(wtb.join("b.txt"), "b\n").unwrap();
    run(&wtb, &["add", "-A"]);
    commit(&wtb, "b");
    let b_tip = git.branch_tip("bead/b").unwrap();

    // Two approvals race into the same goal branch; the per-branch lock serializes them.
    let g1 = git.clone();
    let g2 = git.clone();
    let t1 = std::thread::spawn(move || g1.ff_merge("goal/g", "bead/a"));
    let t2 = std::thread::spawn(move || g2.ff_merge("goal/g", "bead/b"));
    t1.join().unwrap().unwrap();
    t2.join().unwrap().unwrap();

    // Regardless of order, the goal branch is consistent: it contains both beads (tip == b).
    assert_eq!(git.branch_tip("goal/g").unwrap(), b_tip);
    assert!(git.is_ancestor("bead/a", "goal/g").unwrap());
}

#[test]
fn a_non_fast_forward_fails_fast_and_is_not_force_merged() {
    let (dir, path) = repo();
    let git = GitTopology::open(&path);
    git.create_goal_branch("goal/g", "main").unwrap();
    // Bead diverges from a goal that independently advanced.
    let wtbead = dir.path().join("wt-bead");
    git.create_bead_worktree("bead/1", "goal/g", &wtbead)
        .unwrap();
    std::fs::write(wtbead.join("bead.txt"), "bead\n").unwrap();
    run(&wtbead, &["add", "-A"]);
    commit(&wtbead, "bead");
    let wtgoal = dir.path().join("wt-goal");
    git.create_bead_worktree("tmp/goal", "goal/g", &wtgoal)
        .unwrap();
    run(&wtgoal, &["checkout", "-q", "goal/g"]);
    std::fs::write(wtgoal.join("goal.txt"), "goal\n").unwrap();
    run(&wtgoal, &["add", "-A"]);
    commit(&wtgoal, "goal advances");
    let goal_tip = git.branch_tip("goal/g").unwrap();

    let err = git.ff_merge("goal/g", "bead/1").unwrap_err();
    assert!(matches!(err, GitError::NotFastForward { .. }));
    // The goal branch was not force-moved.
    assert_eq!(git.branch_tip("goal/g").unwrap(), goal_tip);
}

#[test]
fn detect_conflict_flags_conflicting_edits() {
    let (dir, path) = repo();
    let git = GitTopology::open(&path);
    git.create_goal_branch("goal/g", "main").unwrap();
    // Two branches edit the SAME file differently → a true conflict.
    let wta = dir.path().join("wt-a");
    git.create_bead_worktree("bead/a", "goal/g", &wta).unwrap();
    std::fs::write(wta.join("README.md"), "from-a\n").unwrap();
    run(&wta, &["add", "-A"]);
    commit(&wta, "a edits README");
    let wtg = dir.path().join("wt-g");
    git.create_bead_worktree("tmp/g", "goal/g", &wtg).unwrap();
    run(&wtg, &["checkout", "-q", "goal/g"]);
    std::fs::write(wtg.join("README.md"), "from-goal\n").unwrap();
    run(&wtg, &["add", "-A"]);
    commit(&wtg, "goal edits README");

    assert!(git.detect_conflict("goal/g", "bead/a").unwrap());
}

#[test]
fn a_crash_between_git_merge_and_db_write_reconciles_on_boot() {
    let (dir, path) = repo();
    let git = GitTopology::open(&path);
    let mut db = db();
    let (project, _goal, bead) = make_project_goal_bead(&mut db);
    git.create_goal_branch("goal/g", "main").unwrap();
    let wt = dir.path().join("wt-bead");
    git.create_bead_worktree("bead/1", "goal/g", &wt).unwrap();
    std::fs::write(wt.join("a.txt"), "a\n").unwrap();
    run(&wt, &["add", "-A"]);
    commit(&wt, "bead");
    let bead_tip = git.branch_tip("bead/1").unwrap();

    // Simulate a crash: record the `merging` intent and run the git ff-merge, but never record
    // `merged` (the daemon died between the two systems).
    let intent = db
        .record_merging(&project, &bead, "goal/g", "bead/1", &bead_tip)
        .unwrap();
    git.ff_merge("goal/g", "bead/1").unwrap();
    assert_eq!(db.merge_state(&intent).unwrap().as_deref(), Some("merging"));

    // Boot reconcile: the recorded sha is on the goal branch → complete the `merged` record.
    let n = reconcile_merges(&mut db, &git).unwrap();
    assert_eq!(n, 1);
    assert_eq!(db.merge_state(&intent).unwrap().as_deref(), Some("merged"));
    // The read model now agrees with git: the bead's merge is recorded ("done" half).
    assert!(db.pending_merges().unwrap().is_empty());
}

#[test]
fn reconcilable_merge_records_the_bead_done_half() {
    let (dir, path) = repo();
    let git = GitTopology::open(&path);
    let mut db = db();
    let (project, _goal, bead) = make_project_goal_bead(&mut db);
    git.create_goal_branch("goal/g", "main").unwrap();
    let wt = dir.path().join("wt-bead");
    git.create_bead_worktree("bead/1", "goal/g", &wt).unwrap();
    std::fs::write(wt.join("a.txt"), "a\n").unwrap();
    run(&wt, &["add", "-A"]);
    commit(&wt, "bead");

    reconcilable_ff_merge(&mut db, &git, &project, "goal/g", "bead/1", &bead).unwrap();
    // Mark the bead Done, then `ready` for a dependent should see it as fully done (merge recorded).
    db.apply_command(
        &IdempotencyKey::new("done"),
        &EntityCommand::SetBeadStatus {
            project: project.clone(),
            bead: bead.clone(),
            status: orc_protocol::domain::DomainStatusKind::Done,
        },
    )
    .unwrap();
    // No dangling intents; the merge is committed.
    assert!(db.pending_merges().unwrap().is_empty());
    let _ = db.ready(&project); // smoke: ready query runs against a recorded merge
}

#[test]
fn never_merges_to_main_unasked() {
    let (dir, path) = repo();
    let git = GitTopology::open(&path);
    let main_before = git.branch_tip("main").unwrap();
    git.create_goal_branch("goal/g", "main").unwrap();
    let wt = dir.path().join("wt-bead");
    git.create_bead_worktree("bead/1", "goal/g", &wt).unwrap();
    std::fs::write(wt.join("a.txt"), "a\n").unwrap();
    run(&wt, &["add", "-A"]);
    commit(&wt, "bead");
    // Merging the bead into the goal branch must never touch main.
    git.ff_merge("goal/g", "bead/1").unwrap();
    assert_ne!(git.branch_tip("goal/g").unwrap(), main_before);
    assert_eq!(
        git.branch_tip("main").unwrap(),
        main_before,
        "main is untouched"
    );
}
