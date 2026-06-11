# Change: Config resolution (`.orc/config` loading)

## Why

The control plane's inputs — the NL hooks, the autonomy posture, the dispatch/merge gates, review-round
limits, plan/goal/delivery involvement, the worker cap, budgets, the on-completion pipeline, the board
roster — live in **`.orc/config`**. The deployed `control-plane` spec **routes** hooks but nothing
**loads** config from disk: the live daemon always runs `OrchestrationConfig::default()` (the engine's
`configure` seam is called only from tests; there is no loader). Consequently **every project runs
Interactive posture, default gates, 3 rounds, all NL hooks empty, involve-me=always** — the control plane,
dispatch brief, gates, delivery pipeline, and (3c) budgets have **no real inputs**. The deployed
`control-plane` "Config NL-hooks are routed" requirement is unsatisfiable on the live path. This change
owns the `.orc/config` schema, its resolution order, the edge loader, and the per-project seed.

## What Changes

- **ADD `config-resolution`** — the on-disk **`.orc/config`** schema (the complete typed + opaque-hook
  field set — no v1 knob silently dropped); the **three-tier Option-merge** resolution (project >
  `config.local` > root/global; absent falls through, present — incl. explicit off — wins; **meaningful
  emptiness banned** in the resolved config; workspace-scope fields **root-tier-only**); the **edge
  loader** producing **one resolved document sliced per consumer** (`OrchestrationConfig` for the fold,
  `BudgetConfig` for cost, `LaunchConfig` for the launch seam, the roster for the board — the engine type
  never carries fields the fold doesn't read); **posture single-home** (config is the settings source:
  `autonomy` dropped from `CreateProject`/`ProjectCreated`; the loader emits `ProjectConfigResolved`
  through the seam and the column becomes a projection — replay-safe by construction); the **worker cap
  read per-project** (`HealthPolicy` keeps only health timing); seeding at project load + boot with one
  re-resolve entry point.

## Impact

- **New capability (spec):** `config-resolution`.
- **Implementation:** `daemon/engine/src/config.rs` already holds the typed `OrchestrationConfig` (no
  loader); add the edge **loader** + the per-project **seed** in `daemon/api`/the composition root; the
  pure fold still receives config as **data** (no file I/O in the fold). v1 `config.toml` is already
  deleted (`clean-slate-cutover`).
- **Depends on:** deployed `control-plane` (the routed hooks) + `lifecycle-engine` (the `OrchestrationConfig`
  consumer). **Out of scope:** the Settings UI that edits config (Phase 4–5) — this is the headless file
  format + loader.
