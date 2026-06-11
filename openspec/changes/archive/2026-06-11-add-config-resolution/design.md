## Context

The orchestration brain (deployed 3a) consumes a typed `OrchestrationConfig`, but `config.rs` is **pure
types only** — `configure` has **zero call sites** (confirmed: no `.configure(` caller anywhere, including
tests), so the live daemon runs `OrchestrationConfig::default()` for every project. v1's config (the
multi-tier NL-hook hierarchy in `notes/v1-2-domain-config.md` §3) was deleted in the clean-slate cutover;
its replacement format + loader are unowned. A deep audit corrected several first-draft assumptions, folded
in below.

**Deployed facts that shape this change:** the resolution order in the deployed doc comments (`config.rs`,
`orchestration.rs`) is **"project > local > global"** (three tiers), matching design narrative §20 — not a
two-tier project>workspace. The **worker cap** is `HealthPolicy.max_workers` (`fold.rs`), reached by a
*different* seam than `configure`. **Posture** is already carried end-to-end (`project.autonomy` →
`ProjectCreated{autonomy}` → the fold seeds `posture`), so `.orc/config` posture is a *second* source that
must be reconciled. The **harness** (`OrchestrationConfig.harness`) is read by the fold to launch every
agent. `involve_in_plan`/`involve_in_delivery` exist but there is **no `involve_in_goal_review`** and no
per-goal override carrier.

## Goals / Non-Goals

- **Goals:** define the `.orc/config` schema (the complete typed + opaque-hook field set), the three-tier
  resolution, the edge loader, and the per-project seed of the fold + the fleet policy + posture.
- **Non-Goals:** the Settings UI (Phase 4–5); interpreting NL-hook semantics; the per-goal involve override
  *carrier* (a goal-model addition — flagged below).

## Decisions

- **Three-tier resolution.** `{project}/.orc/config` > `{project}/.orc/config.local` (machine-local) >
  root/global defaults, merged field-by-field (nearer wins). Matches the deployed doc comments + §20; the
  first-draft two-tier framing was wrong and the deployed comments stand. File is `.orc/config`, TOML content.
- **The complete field set (no v1 knob silently dropped).** Typed: posture; the **three** gate modes
  (dispatch/merge/review); the **dev and goal** round limits; the plan/goal/delivery involve gates; the
  worker cap; the **harness/`agent_cmd`** + launch knobs (yolo flags, agent flags, agent template); budgets
  (workspace monthly cap, per-project caps, alert threshold); the on-completion pipeline; the board roster.
  Opaque NL hooks: branching, worktree-setup, assignment, dev/goal review, **bead-creation**, **tickets**,
  the **judgment-criteria** hooks (`how_to_determine_if_review_passed`, `how_to_address_review_feedback`),
  involve-me. Each v1 knob is mapped here, owned by a sibling, or recorded as dropped.
- **Worker cap: per-project, one home (board-corrected).** The cap is a per-project `OrchestrationConfig`
  field the fold reads via `config_for(project)`; the fleet `HealthPolicy` keeps **only** health timing.
  (The prior framing seeded a per-project value into a fleet singleton — two projects with different caps
  couldn't both be honored, and the cap regained a second home.)
- **Posture: one home (board-corrected — no precedence rule).** Config files are the source of truth for
  *settings*; the store for *state*. `autonomy` is **dropped** from `CreateProject`/`ProjectCreated`
  (direct cutover of the placeholder carrier); the loader emits a typed **`ProjectConfigResolved`** event
  through the transactional seam, updating the `autonomy` column in the same transaction — the column is an
  honest projection of resolved config, the log records every resolution, and boot replay is safe **by
  construction** (resolution events follow creation in the total order; no reconciliation test needed).
- **Sliced resolved config (board-corrected).** One loader, one resolved document, typed **slices** per
  consumer: `OrchestrationConfig` (fold), `BudgetConfig` (cost, 3c), `LaunchConfig` (the launch knobs),
  the roster (3b). The engine's config type never becomes the dumping ground for fields the fold doesn't
  read; cost/board reference their slices, not the fold's type. Workspace-scope fields (the monthly cap)
  are valid only at the root tier — a per-project file cannot redefine a workspace cap.
- **Option-merge; meaningful emptiness banned (board-corrected).** The merge is over `Option`s (absent
  falls through; present — including explicit off — wins), and the **resolved** config types skip/always/
  off as values (`Option<Hook>`, `InvolveGate`, review settings), never empty strings the fold tests.
- **Involve gates: per-project default + per-goal override.** The config value is the per-project default;
  a per-goal override (carried at goal creation) wins where present.
- **One config surface for budgets + roster.** Budgets (3c) and the board roster (3b) are typed fields of
  this `.orc/config`; 3c/3b consume the **resolved** values (cross-referenced in their proposals) — one
  loader, not three. The roster is config data; "user-shapable" = editing the config (the Settings UI,
  Phase 4–5, edits it).
- **Edge loader, pure fold.** The loader lives at the imperative edge; the fold receives config as data via
  `configure`; no file I/O in the fold.

## Risks / Trade-offs

- **Risk:** moving `max_workers` onto config touches `HealthPolicy`/`FleetState`. *Mitigation:* a single
  unified source (DRY); tested that the fold's cap comes from config.
- **Risk:** posture double-source clobber on boot replay. *Mitigation:* the precedence + a boot-replay-order
  test (F4).
- **Risk:** fail-loud on invalid typed fields could brick a project. *Mitigation:* only typed fields fail
  loud; NL/optional default; the error names the field + tier.

## Migration Plan

Direct cutover — v1 `config.toml`/`config.local.toml` already deleted (`clean-slate-cutover`). The
extensionless `.orc/config` (TOML) + the `max_workers`-onto-config move land here; the deployed doc
comments already say "project > local > global" (no rewrite needed). No SQLite migration (config is files).

## Open Questions

- The **per-goal involve override carrier** (a field on `GoalCreated`/goal config) is a **goal-model
  addition** not owned here — flagged for the goal-creation flow (lifecycle/3b). This change owns the
  per-project default + the precedence rule; the carrier itself is out of scope.
- Hot-reload vs (re)load+boot — recommend (re)load+boot; the requirement fixes that the live daemon uses
  the resolved config, not the default.
