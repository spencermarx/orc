# Change: Complete the live execution path

## Why

Phase 3a's orchestration fold makes the right *decisions* into a void: between the pure fold and the real
world (git, tmux, the wire), several execution seams are missing or silently broken — proven against the
deployed code. This change completes the live execution path the right way (direct cutover, no shims):

1. **The fold's agent-control commands are silently dropped.** `apply_domain` routes everything to the
   store seam, which rejects `Launch`/`SendPrompt` and the error is swallowed — **a fold-dispatched bead
   never spawns an agent** (FATAL). Root cause (per the arch board): `CommandKind` complects two command
   families in one enum, so the compiler couldn't object to the misrouting.
2. **The human's commands have no producers.** Nothing constructs `EngineEvent::Approve`/`Resume` — under
   the default Interactive posture every gate parks forever and a QUESTION/BLOCKED answer can't resume the
   worker (the "unanswered gate" class, one layer up).
3. **No project repository location** — `apply_git` can't construct a `GitTopology`; emitted git ops have
   nowhere to execute.
4. **No recorded bead branch/worktree identity, and provisioning never runs on the live path** — a live
   run reaches `FfMerge` with no bead branch; the engineer launches in the wrong directory with no persona.
5. **Beads are title-only** — the dispatch brief (composed inside the fold) and 3b's decomposition lack
   `description`/`acceptance_criteria`.

## What Changes

Requirements **ADDED to the deployed Phase-2/3a specs** (the capabilities exist; this completes the model +
the execution wiring):

- **`command-seam`** — (a) **the command union is split by family** (`CommandKind = Entity(…) |
  AgentControl(…)` under one wire wrapper, companion-tagged) so misrouting is **unrepresentable**, not
  prose-forbidden; (b) agent-control commands execute **via the supervisor** — and the fold-emitted
  `Launch` **IS the client launch path** (one function, two callers — no mirror to drift): fold
  `AgentSpawned` (health + over-cap→Capacity) → `host.launch` → `apply_spawn` (binding) →
  `supervise_pane`; (c) the **human producers**: `Approve{on}` and `ProvideAnswer/Resume` wire commands
  route to `EngineEvent::Approve`/`Resume` so gates release and answers resume workers; (d) the launch
  carrier gains a typed **`PersonaRef::Role(AgentRole) | Named(String)`** selector (role-resolved default;
  3b's per-member discipline personas become purely additive) and carries the **launch knobs**
  (yolo/agent flags, template) seeded later by config-resolution.
- **`domain-model`** — `Project` gains `repo_path`, `worktree_root`, `default_branch`; `Bead` gains
  `description` + `acceptance_criteria`; `Goal`/`CreateGoal`/`GoalCreated` gain the **per-goal involve
  override** carrier (the field the involve gates consume); a bead's branch/worktree identity: **the rule
  generates, the record is authoritative** — branch `orc/bead/<bead_id>` + worktree
  `<worktree_root>/<bead_id>` are **persisted on the bead row at provision time** (NULL until provisioned —
  a typed not-yet-provisioned state; mirrors the deployed `goal.branch` column; rule evolution never
  diverges in-flight beads).
- **`state-store`** — the v3 migration adds: the project columns (`repo_path`/`worktree_root` nullable,
  `default_branch TEXT NOT NULL DEFAULT 'main'`, and a **`kind` discriminant** (`system|real`) with a
  CHECK so "a real project has a repo" is schema-enforced and the system-project exemption is typed, not
  N magic-id comparisons); the bead columns (`description`, `acceptance_criteria`, and the
  provision-recorded `branch`/`worktree`); `SCHEMA_VERSION`→3.
- **`git-topology`** — provisioning git-ops on the live path (goal branch off `default_branch`; bead
  worktree+branch off the goal branch, **recorded to the bead row in the same transaction**); `apply_git`
  executes all ops against the project's configured repo; the engineer launches in its bead worktree with
  its resolved persona; never invoked for a `kind=system` project.

## Impact

- **Deployed specs extended (ADDED):** `command-seam`, `domain-model`, `state-store`, `git-topology`.
- **Implementation:** `protocol` (the command-family split + `PersonaRef` + model fields + `Create*`/
  `*Created` mirrors + views; `ts-rs` + drift gate); `daemon/store` (v3 migration; provision-time recording;
  event-build/materialize); `daemon/engine` (provisioning git-ops; `compose_brief`/`BeadOrch` carry bead
  detail; `Approve`/`Resume` fold entry); `daemon/api` (`apply_domain` exhaustive over the split families;
  the one launch path; `apply_git` real execution); `daemon/orcd` (persona resolution threaded; the
  hardcoded `persona: None` removed).
- **Task order (board-mandated):** the **command routing + human producers land FIRST** (§1 — independently
  landable, zero dependency on the migration), then model/store/git.
- **Milestone M1 ("headless golden path")** is gated on this change + `wire-agent-domain-signals` (core) +
  `add-config-resolution` (core): one integration test — real tmux/git/SQLite, fake-agent fleet, a YOLO
  `.orc/config` — `CreateProject → CreateGoal → CreateBead → dispatch (real spawn, worktree cwd, persona) →
  work → NeedsReview → reviewer verdict → ff-merge → Done → Deliver → GOAL_COMPLETE`.
- **Closes:** the FATAL dispatch gap, the unowned human producers, live git execution, persona injection,
  title-only beads. **Unblocks:** M1, 3b, 3c, Phase 6.
- **Out of scope:** the board (3b), cost (3c), ALL UI incl. project-registration UX (Phase 4–5).
