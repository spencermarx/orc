## Context

Phase 3a (orchestration core) is deployed; its fold makes the right decisions but a **live** end-to-end run
is blocked by gaps in the deployed Phase-2 model + the execution path. A deep audit of the deployed code
(`daemon/store/src/git.rs`, `daemon/engine/src/{fold,orchestration,phase_action}.rs`, `daemon/api/src/
server.rs`, `daemon/store/src/migrate.rs`, `protocol/src/domain/{entity,command,event,view}.rs`) confirmed
the gaps below. Standing bar: do it the right way, defer nothing needed, no shortcuts.

**Deployed starting point:** `Entity::Project{id,workspace,name,autonomy}`; `Entity::Bead{id,goal,title}`;
`Entity::Goal{...,branch,phase}`; `Create*`/`*Created` mirror those minimal fields; `GitOp::{FfMerge,
Rebase}` carry only `{project,goal,bead}` ids; provisioning primitives (`create_goal_branch`/
`create_bead_worktree`) exist but are invoked **nowhere** on the live path; `Launch` carries no worktree
`cwd`; `compose_brief(title, …)` runs **inside** the fold; `SCHEMA_VERSION = 2`; a seeded `proj-system`
project (raw INSERT, no repo) anchors un-orchestrated activity.

## Goals / Non-Goals

- **Goals:** complete the model (`Project` repo location + `default_branch`; `Bead` detail), persist it,
  and wire the **whole live git-execution path** — branch/worktree identity, provisioning, launch-cwd, the
  `apply_git` executor — so emitted git ops run against real git and engineers run in their worktrees.
- **Non-Goals:** the board (3b), cost (3c), all UI incl. project-registration UX (Phase 4–5).

## Decisions

- **Project repo location = `repo_path` + `worktree_root` + `default_branch`.** `default_branch` (default
  `main`) is the base goal branches fork from (a project's default may not be `main`). All three are set at
  `CreateProject` and carried on `ProjectCreated`.
- **Bead branch + worktree: the rule generates, the record is authoritative (board-corrected).** The rule
  (bead branch = `orc/bead/<bead_id>` off the goal branch; worktree = `<worktree_root>/<bead_id>`; one
  shared helper) is the **generator**; the resolved values are **persisted on the bead row at provision
  time** (the same transaction as the provisioning git-op — mirroring `goal.branch` and the merge-journal
  record-reality precedent). NULL = not-yet-provisioned (typed; merge-before-provision unrepresentable).
  Every consumer afterward reads the record — rule/`worktree_root` evolution can never diverge in-flight
  beads. (The prior "no extra column" framing recomputed identity from mutable inputs; the board corrected
  it.)
- **Provisioning is emitted git-ops on the live path.** The fold gains `GitOp::CreateGoalBranch` (emitted
  when a goal is created, off `default_branch`) and `GitOp::CreateBeadWorktree` (emitted at the bead's
  Setup/dispatch, off the goal branch); `apply_git` executes them via the deployed primitives. This keeps
  the architecture consistent (fold emits git intents; shell executes) and satisfies the deployed
  git-topology requirement ("a dedicated worktree is provisioned") on the **live** path.
- **The engineer is launched in its bead worktree.** `apply_spawn`/`LaunchRequest` resolve the bead
  worktree path (from the identity rule) as the run's `cwd`, so the routed `worktree.setup_instructions`
  hook and the work run in the right directory (the supervisor already supports a worktree cwd).
- **The fold's agent-control commands execute via the supervisor (the FATAL fix — board-hardened).** Today
  `apply_domain` routes *all* `CommandKind` through the store seam, which **rejects** `Launch`/`SendPrompt`
  and the error is swallowed — so a fold-dispatched bead never spawns. The board traced the root cause to
  the **type**: one enum complecting two command families invited one dispatcher. The fix is structural:
  **split the union by family** (`Entity(…) | AgentControl(…)`) so the exhaustive match makes misrouting
  unrepresentable; and the fold-emitted `Launch` **IS the client launch path** (one function, two callers —
  a "mirror" would be a twin to keep in sync forever).
- **The human's commands get producers (board finding — unowned).** Nothing constructs
  `EngineEvent::Approve`/`Resume`, so the default Interactive posture parks at every gate with no wire
  release. `Approve{on}` and `ProvideAnswer`/resume wire commands produce them; homed here because this
  change owns the routing seam being rebuilt.
- **The launch carrier is persona- and knob-typed.** `PersonaRef::Role|Named` (role-resolution default;
  3b's per-member disciplines additive on a stable seam) + the launch knobs (yolo/agent flags, template —
  config-resolution seeds them).
- **The system project is typed, not magic-id'd.** A `kind ∈ {system, real}` discriminant + a table CHECK
  ("real ⇒ has repo") makes the exemption queryable and the illegal state unrepresentable at the schema.
- **Persona resolved + injected at launch.** The deployed `control-plane` requirement mandates an additive
  resolved persona, but the composition root hardcodes `persona: None`. At the fold-driven launch, resolve
  `{project}/.orc/{role}.md` > `personas/{role}.md` and pass it as the additive system prompt (thread
  `project_root`/`personas_dir` into the launch host) — finally satisfying the deployed requirement.
- **The fold-change scope, stated honestly.** The git-op **decision** logic is unchanged; but (a) the fold
  emits the new provisioning ops, and (b) the dispatch brief is composed **inside** the fold — so
  `BeadCreated` (event), `BeadOrch` (engine projection), and `compose_brief` gain the bead `description` +
  `acceptance_criteria`. (The prior "fold unchanged" claim was wrong.)
- **Events + views mirror the model.** `ProjectCreated`/`BeadCreated` carry the new fields (so the columns
  populate); `ProjectView`/`BeadView` surface them (the queries + 3b's board input + the reviewer read them).
- **Storage = a v3 `ALTER TABLE ADD COLUMN` step.** Add a contiguous `Step{version:3}` (not an edit to
  step 2 — that would break the on-disk v2→v3 path); bump `SCHEMA_VERSION`→3; update the v2-hardcoded
  migrate tests (`target_is_two`→three, the boot round-trip asserts). Columns added via `ALTER ADD COLUMN`.
- **The system project is exempt.** `proj-system` (reserved, never orchestrated) has **nullable** repo
  columns and is **never git-executed**; `apply_git` is never invoked for it. This reconciles "a real
  project requires a repo" with the seeded row (the `ALTER ADD COLUMN` is therefore nullable, sound on the
  seeded row).

## Risks / Trade-offs

- **Risk:** broader fold/wire surface than a two-field add. *Mitigation:* the changes are mechanical and
  gated (`ts-rs` drift + round-trip + `never`-default; real-git integration tests replace the injected-
  result stubs for the execution path).
- **Risk:** `ALTER ADD COLUMN NOT NULL` fails on the seeded row. *Mitigation:* repo columns are nullable
  (system project exempt); real projects are constructed with the fields via `CreateProject`.
- **Risk:** scope creep into registration UX. *Mitigation:* explicitly out of scope — model + carrier only.

## Migration Plan

Direct cutover. One v3 `ALTER ADD COLUMN` step (project: `repo_path`, `worktree_root`, `default_branch`;
bead: `description`, `acceptance_criteria`) advancing `SCHEMA_VERSION`→3 under the deployed boot order
(migrate → integrity → rebuild-read → reconcile → resume); `ts-rs` regenerated; drift/round-trip/`never`-
default gates hold; `migrations/CHANGELOG.md` entry; v2-hardcoded tests advanced.

## Open Questions

- None blocking. (The bead branch/worktree identity is fixed by rule above; `default_branch` defaults to
  `main`; `proj-system` is exempt.)
