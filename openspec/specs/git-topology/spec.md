# git-topology Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-2-state-engine. Update Purpose after archive.
## Requirements
### Requirement: Goal and bead branch topology
A goal SHALL have a branch off the project's main/default branch; each bead SHALL branch off the **goal
branch** and run in its own **git worktree**. Operations run against **real git**.

#### Scenario: A bead branches off the goal branch in its own worktree
- **WHEN** a bead is created under a goal
- **THEN** its branch is created off the goal branch and a dedicated worktree is provisioned for it

### Requirement: Serialized fast-forward merge
An approved bead SHALL **fast-forward-merge** into the goal branch, and merges into a given goal branch
SHALL be **serialized** (a per-goal-branch merge queue) so concurrent approvals cannot corrupt it.

#### Scenario: Concurrent approved beads merge one at a time
- **WHEN** two approved beads are merged into the same goal branch concurrently
- **THEN** they ff-merge one at a time in order, and the goal branch is consistent afterward

### Requirement: Rebase and conflict detection as primitives
The topology layer SHALL provide a **rebase operation** (replay a diverged bead branch onto the goal
branch) and **conflict detection** as callable primitives, and the fast-forward merge SHALL **fail fast**
(never force) when the bead is not a fast-forward or a true conflict exists — surfacing the conflict. The
*decision* to rebase-then-merge, and the conflict-resolver *agent*, are Phase-3 orchestration.

#### Scenario: A non-fast-forward fails fast, not force-merged
- **WHEN** a bead is not a fast-forward of the goal branch
- **THEN** the ff-merge fails fast and the divergence/conflict is surfaced, rather than being force-merged

### Requirement: Reconcilable cross-system merge consistency
A fast-forward merge spans two non-atomic systems (git + SQLite), so it SHALL be a **two-phase,
reconcilable** operation: the store records a `merging` intent (in the command transaction) **before** the
git operation; the git operation runs; a second transaction records `merged` keyed on the **resulting
commit sha**. The **boot reconcile** SHALL re-derive merge state by comparing the recorded sha against the
goal branch and complete or roll forward any merge interrupted by a crash, so the read model never diverges
from the actual branch.

#### Scenario: A crash between the git merge and the DB write reconciles on boot
- **WHEN** the daemon crashes after the git ff-merge succeeds but before the `merged` record commits
- **THEN** on boot the reconcile finds the recorded sha on the goal branch and completes the `merged`
  record, leaving the read model consistent with git — no re-merge and no lost merge

### Requirement: Never merge to main unasked
The system SHALL NOT merge a goal branch into the project's main/default branch without an explicit
request.

#### Scenario: Goal completion does not touch main
- **WHEN** a goal's beads are all merged into the goal branch
- **THEN** the goal branch is presented, and main is not modified absent an explicit merge request

### Requirement: Branch and worktree are provisioned on the live execution path
The engine SHALL emit provisioning git-ops the shell executes against real git: a **goal branch** created
off the project's `default_branch` when a goal is created, and a **bead worktree + branch** created off the
goal branch at the bead's Setup/dispatch (resolved via the deterministic bead identity). So a live run
never reaches `FfMerge` with a non-existent branch (the deployed git-topology "a dedicated worktree is
provisioned" requirement is satisfied on the **live** path, not only at the primitive level).

#### Scenario: Goal branch and bead worktree exist before work and merge
- **WHEN** a goal is created and a bead enters Setup/dispatch
- **THEN** the goal branch is provisioned off `default_branch` and the bead's worktree+branch off the goal
  branch, before the engineer works and before any ff-merge

### Requirement: Git operations execute against the project's configured repository
The shell (`apply_git`) SHALL construct the `GitTopology` from the project's persisted `repo_path` +
`worktree_root` and execute the engine's emitted `EngineCommand::Git` ops (create-goal-branch /
create-bead-worktree / ff-merge / rebase / reconcile) against the **real** project repository. Provisioning
**records** the resolved bead branch+worktree on the bead row (same transaction); every subsequent op
(merge/rebase/reconcile, the merge-intent journal) reads the **recorded** value (preserving
reconcile-by-sha). `apply_git` SHALL **never** be invoked for a `kind='system'` project.

#### Scenario: Emitted git ops run against the real project repo
- **WHEN** the engine emits a git op for a bead under a real project
- **THEN** the shell executes it against that project's repository using the resolved bead branch/worktree,
  and the merge-intent journal records the resolved branch
- **AND** no git op is ever executed for the system project

### Requirement: The engineer is launched in its bead worktree
A dispatched engineer SHALL be launched with its run `cwd` set to the bead's worktree
(`<worktree_root>/<bead_id>`), so its work and the routed `worktree.setup_instructions` hook run in the
correct directory.

#### Scenario: A dispatched engineer runs in its worktree
- **WHEN** an engineer is launched for a bead
- **THEN** its `cwd` is the bead's provisioned worktree, where the setup hook and its work execute

