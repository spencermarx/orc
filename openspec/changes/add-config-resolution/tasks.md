# Tasks — Config resolution (`.orc/config` loading)

> Closes the SEV-1 wiring gap (the live daemon runs `OrchestrationConfig::default()`). Board-corrected:
> one loader → **sliced** resolved config (fold / cost / launch / board each get only their fields);
> posture gets **one home** (config; the column becomes a projection); Option-merge bans meaningful
> emptiness; the worker cap is per-project (no fleet-singleton second home). Real config files in temp
> dirs; no sleeps.

## 1. The schema (complete field set, typed + sliced)
- [ ] 1.1 **Typed** fields: posture; gate modes (**dispatch/merge/review**); **dev + goal** round limits; plan/goal-review/delivery involve gates (per-project defaults; per-goal overrides ride the goal model, `complete-live-execution-path`); **worker cap**; **harness/`agent_cmd`** + launch knobs; budgets (workspace monthly cap **root-tier-only**, per-project caps, alert threshold); on-completion pipeline; board roster.
- [ ] 1.2 **Opaque NL-hook** fields: branching, worktree-setup, assignment brief, dev/goal review instructions, bead-creation, tickets, the judgment-criteria hooks, involve-me.
- [ ] 1.3 **Slices per consumer**: the resolved document yields `OrchestrationConfig` (fold-read fields only), `BudgetConfig` (3c), `LaunchConfig` (the launch seam), the roster (3b) — the engine type never carries cost/launch fields.
- [ ] 1.4 **Resolved-config typing**: ban meaningful emptiness — `Option<Hook>`/typed review settings/`InvolveGate` at the resolved layer; the fold's `is_set()` string-emptiness tests become exhaustive matches.
- [ ] 1.5 **Audit every v1 knob** (`notes/v1-2-domain-config.md` §3): each maps, is owned by a named sibling, or is recorded as dropped.

## 2. Three-tier Option-merge + edge loader
- [ ] 2.1 Resolution **project > local (`config.local`) > root/global**, merged field-by-field over `Option`s (absent falls through; present — incl. explicit off — wins); missing file → nothing; workspace-scope fields valid only at root (fail loud at project tier); invalid typed → fail loud naming field+tier.
- [ ] 2.2 The **edge loader** (TOML) produces the typed slices.

## 3. Seeding (one home per fact)
- [ ] 3.1 Seed at **project load + boot**; re-seed on (re)load; expose **one re-resolve entry point** (for a later Settings surface; no hot-watch).
- [ ] 3.2 **Posture single-home**: drop `autonomy` from `CreateProject`/`ProjectCreated` (direct cutover; `ts-rs` regen + companion tags); the loader emits **`ProjectConfigResolved{posture,…}`** through the seam (new `EventKind` + tag), updating the `autonomy` column in the same transaction (column = projection of config). Replay-safe by construction — test boot replay.
- [ ] 3.3 The **worker cap is per-project**: dispatch/`ready()` reads it from `config_for(project)`; `HealthPolicy` keeps only health timing (remove the cap from the fleet singleton).
- [ ] 3.4 `LaunchConfig` (yolo/agent flags, template) seeds the launch seam (`complete-live-execution-path`'s carrier); `BudgetConfig` seeds cost (3c).

## 4. Cross-change references
- [ ] 4.1 Reciprocal notes: 3b (roster source = this config) and 3c (budget source = this config) — bidirectional ownership; the roster *type* is defined once, here.

## 5. Validation
- [ ] 5.1 Tests (temp files): project>local>root precedence incl. explicit-off vs absent; missing/partial; invalid typed fail-loud; workspace-scope-at-project-tier fail-loud; slices contain only their fields; two projects with different caps each honored; posture replay.
- [ ] 5.2 `openspec validate add-config-resolution --strict`; `cargo fmt --check` + `clippy -D warnings`; lanes + gates green.
