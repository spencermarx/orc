# Change: Close the homeless backend gaps (the final backend-completion pass)

## Why

The backend is *functionally* complete (a goal runs the lifecycle headless on real tmux+git, interruption-
proof), but a two-auditor sweep of the deployed code + the archived specs found **backend gaps with no
future-phase home** — and the largest is **load-bearing**: a deployed spec is currently unsatisfiable on
the live path. Per the rule "no backend gap may float," this change closes them before Phase 4 (frontend).

The gaps (G = close here; the sweep's full ledger is in `design.md`):

1. **(G1, Critical) No Captain agent is ever provisioned.** The fold launches engineers, reviewers,
   scouts, board-members, and conflict-resolvers — but **nothing launches the `Captain` agent that inhabits
   a goal**. The deployed `co-planning-board` spec *requires* "the Captain (the goal-orchestrator agent
   already inhabiting the goal)" to synthesize the plan; `lifecycle-engine` asserts "a captain is launched
   `Launch{inhabits=goal}`"; `execute_delivery` reads `g.run` (the captain) and silently does nothing when
   it is `None`. **No Captain exists** — the e2e papers over it by hand-launching one. The captain↔project
   recursion tier has no live inhabitant; autonomous planning cannot happen.
2. **(G2) The project-orchestrator identity was never decided** — who supervises Captains. (Resolved here:
   the **fold is the project/root orchestrator**; the Captain is the only agent of the tier — see design.)
3. **(G3, High) The cost monthly budget window has no wall-clock.** `at_ms` is uptime-relative; the
   workspace cap is computed all-time (not calendar-month); an open `ESCALATION{cause:Budget}` is never
   re-evaluated without new spend — so a new month with idle agents never auto-clears. (Project-cap +
   raised-cap work today.)
4. **(G4) Dead config: parsed hooks with no consumer** — `config.branching` (routed nowhere; the goal
   branch is named deterministically) and `config.gates.review`/`ask_before_reviewing` (no behavioral
   effect; dev review is always-on and the two binary gates are dispatch+merge).
5. **(G5) The Investigate (Scout) phase is launchable-but-dead** — a Scout launches on entry, but **no
   fold arm advances Investigate → Plan** and no scout-findings→Plan hand-off exists.
6. **(G6) The whole `RoutedHooks` slice is resolved-and-dropped** — `bead_creation`, `dev_review_judgment`,
   and `tickets` are parsed into `ResolvedConfig.hooks` but have **zero production readers** (only
   `resolved.orchestration/launch/roster/budget` are consumed at the edge). `bead_creation` is **G1-class
   (unsatisfiable deployed spec)**: `co-planning-board` *requires* decompose to author bead acceptance
   criteria "via the routed `bead_creation` hook, **not** the deployed empty-acceptance fold helper" — yet
   the live decompose path uses exactly that empty-acceptance helper (`acceptance_criteria: String::new()`).

A latent defect closing G1 surfaces (caught by the audit board): the goal's bound run is set for **any**
goal-inhabitant's signal, so once a Captain is provisioned a later Scout/reviewer signal would **clobber
`goal.run`** and delivery would drive a dead run. This change binds `goal.run` **by role** (Captain only).

Two further homeless items are **dispositioned to an explicit phase home** (not closed here, because they
are scaling/ops concerns better suited to Phase 8 — see design): **activity-log retention/compaction** and
the **wire `Seq` u32→u64 widening**. This change updates the plan to home them in Phase 8, so nothing floats.

## What Changes

- **MODIFY/ADD `lifecycle-engine`** — **the Captain agent is provisioned per goal** (the fold is the
  project/root orchestrator; the Captain inhabits each goal, launched at goal entry via the one live launch
  path + `run_binding.role`, cap-counted, continuity-reconciled — so the board has a Captain to synthesize
  and delivery has a run to drive); **`goal.run` is bound by role (Captain only)** so no Scout/reviewer
  signal clobbers it; a goal **enters and runs the rail end-to-end in production** (rail-start entry;
  **Investigate → Plan advances on Scout completion**, scout findings seeding the board's planning input —
  reusing the deployed per-phase advances, adding only this arm); the **resolved NL hooks are routed to
  live consumers** — `branching` at the branch-naming seam, **`bead_creation` at decomposition (authoring
  bead acceptance criteria, replacing the empty-acceptance helper)**, `dev_review_judgment` into the
  dev-review brief.
- **ADD `cost`** — a **wall-clock month window**: the workspace cap is computed over the **current calendar
  month** (a `Clock` threaded into cost, mirroring the engine's `now_ms`-as-data), and a **low-frequency
  re-evaluation tick** detects a month roll (or a cap raise) and emits `BudgetCleared` → `ResolveCondition`,
  closing the autonomous-un-pause-without-new-spend gap.
- **MODIFY `config-resolution`** — **no parsed field without a live consumer**: `gates.review`/
  `ask_before_reviewing` and the **`tickets`** hook are **deleted** end-to-end (vestigial — v1 has no
  ticketing capability; direct cutover, no dead config); the `hooks` slice is **seeded to consumers**
  (`branching`, `bead_creation`, `dev_review_judgment` per the lifecycle-engine delta) rather than
  resolved-and-discarded.
- **Plan edits (homing, not closing):** §8 gains **activity-log retention/compaction** and the **wire `Seq`
  u32→u64 widening** (each with an owner), so the two ops/protocol concerns are no longer homeless.

## Impact

- **Deployed specs touched:** `lifecycle-engine` (MODIFIED + ADDED), `cost` (MODIFIED), `config-resolution`
  (MODIFIED — fields removed). The deployed **`co-planning-board`** bead-authoring requirement (decompose
  via the routed `bead_creation` hook, not the empty helper) is **satisfied on the live path** by this
  change (no spec text change — it captures the obligation in the `lifecycle-engine` hooks-routing delta).
  No new top-level capability.
- **Already-deployed primitives reused (do NOT re-add):** the one live launch path + `AgentControl(Launch{
  inhabits})` + `apply_spawn` (`complete-live-execution-path`); `run_binding.role` + the fleet reconcile +
  hydration (`add-restart-and-resume-continuity` — it already *reconciles a live captain if one exists*);
  the parametric supervised-worker protocol + `CaptainUnderProject` tier + `goal_signal` folding (3a/M2);
  the `captain` persona (3a); the store `SystemClock`/`Clock` + `workspace_spend_usd(since_ms)` +
  `govern_budget`/`govern_scope`/`EscalationHandled` (3c); the existing watchdog `interval` pattern (api).
- **Implementation:** `daemon/engine` (the `GoalCreated`→Captain launch + the `goal.run`-by-role bind + the
  Investigate→Plan advance + the hooks routing incl. decompose authoring beads from `bead_creation` instead
  of the empty helper; pure fold — the launch is an emitted command); `daemon/api` (the cost re-evaluation
  pass + the calendar-month `since_ms`; seed the resolved `hooks` slice to consumers); `daemon/cost` +
  `protocol` (the `Clock`/month-window threading); `daemon/api/src/config.rs` + `daemon/engine/src/config.rs`
  (drop `gates.review` + `tickets`); the e2e
  drops its manual captain launch. New wire variants (if any) carry companion `*Tag`+`ALL` + `ts-rs`.
- **Out of scope:** all UI (Phase 4–5); `LaunchKnobs.template` (Phase 6); retention + `Seq`-widening
  (homed to Phase 8 by this change, implemented there). Conflict-resolver live spawn, the goal-review
  reviewer, `BudgetConfig`'s home, and every `EngineEvent`/`EngineCommand` producer/executor were verified
  **already wired** (not gaps).
- **Decisions to confirm at review (design.md):** (a) `gates.review` **delete vs wire** (recommend delete);
  (b) the cost month window **UTC calendar-month vs rolling-30d** (recommend UTC calendar-month); (c)
  whether this lands as one change or splits the Captain tier from the small ops fixes (recommend one).
