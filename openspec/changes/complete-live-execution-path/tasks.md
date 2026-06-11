# Tasks — Complete the live execution path

> Direct-cutover completion of the execution path between the deployed pure fold and the real world
> (tmux, git, the wire), so the deployed Phase-3a orchestration runs LIVE. **Board-mandated order: §1
> (command routing + human producers) lands FIRST** — independently landable, zero dependency on the
> migration. Real collaborators (real tmux/git/SQLite); no sleeps. The git-op *decision* logic in the fold
> is unchanged; the fold gains provisioning ops, the Approve/Resume entries, and bead-detail in the brief.

## 1. Live command execution (the FATAL fix + the human producers) — FIRST
- [x] 1.1 **Split the command union by family**: `CommandKind = Entity(EntityCommand) | AgentControl(AgentCommand)` (one wire wrapper; companion `*Tag`+`ALL` per family; `ts-rs` regen) — misrouting becomes unrepresentable.
- [x] 1.2 `apply_domain` matches the families **exhaustively**: entity → the transactional store seam (unchanged); agent-control → the supervisor. The fold-emitted `Launch` **IS the client launch path** (one function, two callers): fold `AgentSpawned` (health + `over_cap`→Capacity) → `host.launch` → `apply_spawn(over_cap)` → `supervise_pane`. Fold-emitted `SendPrompt` resolves the run's pane and delivers. (`AnswerPrompt`/`Halt` stay client-only.)
- [x] 1.3 **Human producers**: `Approve{on}` → `EngineEvent::Approve` (gate release); `ProvideAnswer`/resume → `EngineEvent::Resume` (deliver + `ResolveCondition` + resume). Test: an Interactive merge gate is releasable over the wire; an answered QUESTION resumes the worker.
- [x] 1.4 **Persona at launch**: the typed `PersonaRef::Role|Named` selector on the launch carrier; default Role resolution `{project}/.orc/{role}.md` > `personas/{role}.md`, additive; the hardcoded `persona: None` removed. The carrier also accepts the launch knobs (yolo/agent flags, template — seeded later by config-resolution).

## 2. Domain model + wire (entity / command / event / view)
- [x] 2.1 `Entity::Project` gains **`repo_path`**, **`worktree_root`**, **`default_branch`**; `CreateProject` + `ProjectCreated` mirror them; `ProjectView` surfaces them.
- [x] 2.2 `Entity::Bead` gains **`description`** + **`acceptance_criteria`**; `CreateBead` + `BeadCreated` mirror them; `BeadView` surfaces them.
- [x] 2.3 `Goal`/`CreateGoal`/`GoalCreated` gain the optional **per-goal involve overrides** (plan/goal-review/delivery).
- [x] 2.4 The bead **identity rule as the generator** (one shared helper: `orc/bead/<bead_id>`; `<worktree_root>/<bead_id>`); the **record is authoritative** (see §4.2).
- [x] 2.5 Regenerate `ts-rs`; **drift + round-trip + `never`-default** gates green (both directions).

## 3. Store (v3 migration + populate)
- [x] 3.1 The contiguous **`Step{version:3}`**: project `repo_path`/`worktree_root` (nullable) + `default_branch NOT NULL DEFAULT 'main'` + the **`kind` discriminant** (`system|real`, backfill `proj-system`, the table CHECK "real ⇒ has repo"); bead `description`/`acceptance_criteria` + nullable **`branch`**/**`worktree`**; goal involve-override carriers. **Do not edit step 2.**
- [x] 3.2 Bump **`SCHEMA_VERSION`→3**; update the v2-hardcoded tests.
- [x] 3.3 The command seam builds events/rows/views with the new fields; tested on a fresh DB and a prior-schema v2 DB through the deployed boot order; `migrations/CHANGELOG.md` entry.

## 4. Live git-execution path
- [x] 4.1 The fold emits **`GitOp::CreateGoalBranch`** (goal create, off `default_branch`) and **`GitOp::CreateBeadWorktree`** (bead Setup/dispatch, off the goal branch).
- [x] 4.2 `apply_git` constructs the `GitTopology` from the project's repo location and executes ALL ops against **real git**; **provisioning records the resolved bead branch/worktree on the bead row in the same transaction**; merge/rebase/reconcile + the merge-intent journal read the **recorded** value. Never invoked for `kind='system'`.
- [x] 4.3 **Launch in the bead worktree**: the launch resolves the **recorded** worktree as the run `cwd`; the engineer (and its `worktree.setup_instructions` hook) run there.
- [x] 4.4 Real-git integration tests (temp repos): provision → work → ff-merge / rebase-on-divergence → reconcile (the full divergence/conflict matrix may trail the first provision→merge slice).

## 5. Dispatch brief (fold)
- [ ] 5.1 `BeadOrch` stores the bead `description`/`acceptance_criteria` (from `BeadCreated`); `compose_brief` composes them with the goal + routed assignment NL hook.

## 6. Validation + M1
- [ ] 6.1 `openspec validate complete-live-execution-path --strict`; `cargo fmt --check` + `clippy -D warnings`; full Rust suite; `pnpm -r build/lint/test`; wire-drift + `no-v1-survivors` gates green.
- [ ] 6.2 **The M1 "headless golden path" integration test** (gated also on domain-signals core + config-resolution core): real tmux/git/SQLite + fake-agent fleet + a YOLO `.orc/config` — `CreateProject → CreateGoal → CreateBead → dispatch (real spawn, worktree cwd, persona) → work → NeedsReview → reviewer verdict → ff-merge → Done → Deliver → GOAL_COMPLETE`.
