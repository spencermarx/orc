# config-resolution Specification

## Purpose
The on-disk **`.orc/config`** schema and its edge loader — the per-project control-plane inputs the
deployed `control-plane` routes but nothing loaded (the live daemon ran `OrchestrationConfig::default()`
for every project). It owns the complete typed + opaque-hook field set (no v1 knob silently dropped),
the three-tier Option-merge resolution (`{project}/.orc/config` > `config.local` > root/global; absent
falls through, present — incl. explicit off — wins; meaningful emptiness banned; workspace-scope fields
root-tier-only; fail-loud naming field + tier), the one resolved document **sliced per consumer**
(`OrchestrationConfig` for the fold, `BudgetConfig` for cost, `LaunchConfig` for the launch seam, the
roster for the board), the per-project seed at load + boot through one re-resolve entry point, the
**posture single-home** cutover (config is the settings source; the `autonomy` column is a replay-safe
projection via `ProjectConfigResolved`), and the **per-project worker cap** (read at dispatch; the fleet
`HealthPolicy` keeps timing only).
## Requirements
### Requirement: The `.orc/config` schema and three-tier resolution
Configuration SHALL be loaded from on-disk **`.orc/config`** resolved across **three tiers, nearer wins**:
**`{project}/.orc/config` > `{project}/.orc/config.local` (machine-local) > root/global defaults**, merged
field-by-field over **`Option`s** — an **absent** field falls through to the outer tier; a **present**
field (including an explicit off/skip value) wins. **Meaningful emptiness is banned in the resolved
config**: skip/always/off semantics are typed values (`Option<Hook>`, `InvolveGate`, review settings),
never an empty string the fold tests for control flow. **Workspace-scope fields** (the workspace monthly
budget cap) are valid **only at the root/global tier** — a project-tier value for a workspace-scope field
fails loud. A missing file at any tier contributes nothing (not an error); an invalid typed field fails
loudly, naming the field + tier.

#### Scenario: Three-tier Option-merge with typed emptiness
- **WHEN** a field is set at project tier, another only at local, a third only at root — and one field is
  explicitly set to its off value at the project tier
- **THEN** the resolved config is the nearest-present-wins merge; the explicit off wins over the outer
  tiers (absent ≠ explicitly-off); NL hooks pass through verbatim; a workspace-scope field at the project
  tier fails loud

### Requirement: The complete field set, typed and sliced per consumer
The schema SHALL carry as **typed** fields: the autonomy **posture**; the **gate modes** (dispatch, merge);
the **dev and goal review-round limits**; the **plan / goal-review / delivery involve gates** (per-project
defaults; the per-goal override carrier lives on the goal model); the **worker cap**; the **harness**
(`agent_cmd`) + launch knobs (yolo/agent flags, template); the **budgets** (workspace monthly cap — root
tier only; per-project caps; alert threshold); the **on-completion pipeline**; the **board roster**. It
SHALL carry as **opaque NL-hook strings** (routed, never parsed): branching, worktree-setup, assignment
brief, dev/goal review instructions, bead-creation, tickets strategy, the judgment-criteria hooks,
involve-me. **Every** v1 knob SHALL map to a field, be owned by a named sibling change, or be recorded as
intentionally dropped. The loader SHALL produce **one resolved document sliced per consumer** —
`OrchestrationConfig` (only what the fold reads), `BudgetConfig` (cost, 3c), `LaunchConfig` (the supervisor
launch knobs), the roster (the board, 3b) — so the engine's config type never carries fields the fold
doesn't read.

There SHALL be **no `review` gate mode and no `ask_before_reviewing` field** in the schema or any resolved
slice: dev review is **always-on** (the deployed review loop runs unconditionally; the two binary
human-judgment gates are **dispatch** and **merge**), so a `review` gate mode is a parsed knob with no
behavioral consumer and is **deleted end-to-end** (direct cutover — no dead config).

Every **routed natural-language hook that is resolved SHALL have a live consumer**, or be deleted. The
loader's routed-hooks slice (the `hooks` slice resolved today as `bead_creation`, `dev_review_judgment`,
`tickets`) is currently resolved and dropped (no production reader); this change resolves that: **`branching`**
(goal-branch creation), **`bead_creation`** (decomposition — authoring bead acceptance criteria),
**`dev_review_judgment`** (the dev-review brief), and the launch-time hooks (worktree-setup, assignment
brief, involve-me, judgment-criteria) all reach consumers per `lifecycle-engine`. The **`tickets`** hook
SHALL be **deleted** — v1 has no ticketing consumer or capability, so it is recorded as **intentionally
dropped** (direct cutover — no dead config), to return only with a future ticketing capability. The
routed-hooks slice SHALL be **seeded to its consumers like the other slices** (not resolved-and-discarded).

#### Scenario: One loader, sliced consumers
- **WHEN** a `.orc/config` sets posture, gates, round limits, the harness, the worker cap, budgets, a
  roster, and NL hooks
- **THEN** one resolution produces the typed slices: the fold receives `OrchestrationConfig`, cost receives
  `BudgetConfig`, the launch seam receives `LaunchConfig`, the board its roster, and the routed hooks reach
  their lifecycle consumers — none carrying another's fields

#### Scenario: No vestigial knobs; every resolved hook has a consumer
- **WHEN** the schema and resolved slices are inspected
- **THEN** no `review` gate mode / `ask_before_reviewing` field and no `tickets` hook exist, and every
  remaining routed hook (`branching`, `bead_creation`, `dev_review_judgment`, plus the launch-time hooks)
  resolves to a value delivered to a live consumer — so no parsed field is resolved-and-dropped

### Requirement: Config is the source of truth for settings; the store projects it
Posture SHALL have **one home** — config files are the source of truth for *settings*; the store is the
source of truth for *state*. `autonomy` is **dropped from `CreateProject`/`ProjectCreated`** (direct
cutover of the placeholder carrier); after resolving, the loader SHALL emit a typed
**`ProjectConfigResolved{posture, …}`** event through the transactional seam, updating the project row's
`autonomy` column in the same transaction — the column becomes an honest **materialized projection of
resolved config**, the activity log records every resolution, and boot-replay ordering is safe **by
construction** (no precedence rule, no reconciliation test). `ProjectView` continues to surface it.

#### Scenario: One home for posture; replay-safe by construction
- **WHEN** a project's `.orc/config` sets YOLO and the daemon boots (or the project reloads)
- **THEN** the loader emits `ProjectConfigResolved{posture: Yolo}` through the seam; the column, the view,
  and the fold all reflect it; no `CreateProject` autonomy exists to fight it on replay

### Requirement: The loader seeds each consumer at the edge; the cap is read per project
The resolved slices SHALL be seeded at **project load + daemon boot** (re-seed on (re)load; one
**re-resolve entry point** exposed so a later Settings surface can trigger it without a restart): the fold
via `configure` (config as **data**, no file I/O in the fold); the launch seam with `LaunchConfig`; cost
with `BudgetConfig`. The **worker cap is per-project config read by the fold from the project's
`OrchestrationConfig`** (dispatch consults `config_for(project)`); the fleet `HealthPolicy` keeps only
health timing (stall/restart/respawns) — the cap does not live in a second, fleet-singleton home.

#### Scenario: The live daemon runs each project's config; the cap is per-project
- **WHEN** two projects configure different worker caps and the daemon boots
- **THEN** each project's dispatch honors its own cap (read from its config slice, not a fleet singleton),
  the NL hooks route from the resolved config, and the fold performed no file I/O

