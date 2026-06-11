## ADDED Requirements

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
