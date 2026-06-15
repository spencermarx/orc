# Tasks — Close the homeless backend gaps

## 1. Captain provisioning (G1/G2) — the load-bearing fix

- [x] 1.1 In `daemon/engine/src/orchestration/read_model.rs` (the `GoalCreated` arm), emit an
  `AgentControl(Launch{inhabits=Goal(goal)})` command for `AgentRole::Captain` with the deployed `captain`
  persona — the fold stays pure (the launch is an emitted command, executed by the one live launch path).
- [x] 1.2 Bind the Captain run via `run_binding.role` (reuse `launch_run`); confirm it counts against the
  per-project worker cap (dispatch reads `config_for(project)`).
- [x] 1.3 Verify continuity already restores it: the fleet reconcile (`server.rs` ~450) + hydration
  (`hydrate.rs` ~341) re-bind a live captain by role on boot — wire the producer so the existing reconcile
  arm has a Captain to find; add a hydration==live-fold equivalence case covering a goal with a live Captain.
- [x] 1.4 **Bind `goal.run` by role (critical — the clobber fix).** In `goal_signal` (`worker.rs:119-129`)
  set `goal.run = Some(run)` **only when `run_binding.role == Captain`**; a Scout/board-member/reviewer
  signal on the same goal MUST fold without rebinding `goal.run`. Confirm `execute_delivery` (`delivery.rs`)
  then finds `g.run = Some(captain)`; the board's synthesis (`board.rs`) folds the Captain's goal
  `WorkerSignal` (no new DomainSignal arm). Test: a Scout signal after a Captain is bound does not steal
  `goal.run`.
- [x] 1.5 **Delete** the e2e/harness manual Captain launch (`harness/support/tests/live_execution.rs` ~1715);
  the rail now provisions it.

## 2. The rail runs end-to-end in production (G1/G5)

- [x] 2.1 Ensure a `GoalCreated` goal enters at the rail-start phase (Investigate) and is driven by the fold
  with **no pre-seeded downstream `phase:`**.
- [x] 2.2 Add the **Investigate → Plan** fold transition on Scout completion (`worker.rs` Scout/Found arms +
  `phase_action.rs`/`phase.rs`); carry the **scout findings as the board's planning input** (seed the board
  context from the investigation).
- [x] 2.3 Real-tmux integration test: drive a **single `CreateGoal`** through Investigate → Plan (board +
  real Captain synthesis) → Decompose → Dispatch → … → Deliver, no hand-launched Captain, no hardcoded phase.

## 3. Route the unconsumed natural-language hooks (G4 + G6)

- [x] 3.1 **`branching`** (read nowhere; `engine/src/config.rs:133`, `api/src/config.rs:475`): thread it to
  the seam that **mints** the goal branch name — the branch name is decided store-side at goal/branch
  creation (read back via `db.goal_branch(goal)`), so add the hook field to the `CreateGoalBranch` command /
  branch-naming path (not merely at op execution). Verbatim, unparsed. Test: the hook reaches the naming seam.
- [x] 3.2 **`bead_creation`** (G6, load-bearing — `RoutedHooks.bead_creation`, `api/src/config.rs:231-239,
  524-533`, resolved into `ResolvedConfig.hooks` and dropped): route it into **decomposition** so each
  `CreateBead` authors acceptance criteria from the hook — **replace the empty-acceptance fold helper**
  (`engine/src/orchestration/mod.rs:538` hardcodes `acceptance_criteria: String::new()`). This satisfies the
  deployed `co-planning-board` requirement (decompose authors beads via the routed hook, not the empty
  helper), currently unsatisfiable on the live path. Test: a configured `bead_creation` hook yields non-empty
  authored acceptance criteria on emitted `CreateBead`s.
- [x] 3.3 **`dev_review_judgment`** (G6 — also dropped today): route it into the dev-review reviewer's brief
  at dev-review launch. Test: a configured hook reaches the reviewer brief.
- [x] 3.4 Seed the resolved `hooks` slice to its consumers at the edge (`api/src/server.rs:522-533` consumes
  `orchestration/launch/roster/budget` but never `resolved.hooks` — wire it), so the slice is no longer
  resolved-and-discarded.

## 4. Delete the vestigial config (G4 + G6)

- [x] 4.1 Remove `gates.review` / `ask_before_reviewing` from `daemon/engine/src/config.rs:60` and the
  resolved config in `daemon/api/src/config.rs`, plus the schema/`GateMode` set and any `protocol` wire field
  — direct cutover, no dead config (dev review stays always-on; gates remain dispatch + merge).
- [x] 4.2 **Delete the `tickets` hook** (G6 — `RoutedHooks.tickets`, `[tickets] strategy`): v1 has no
  ticketing consumer or capability, so remove it from `RoutedHooks` / the resolver / the schema (intentionally
  dropped; returns only with a future ticketing capability). Direct cutover.
- [x] 4.3 Update config tests/fixtures that referenced `review`/`tickets`; regenerate wire types via `ts-rs`
  under the drift gate; confirm `GATE_KINDS` stays 4 (this is a config gate-*mode*, distinct from `GateKind`).

## 5. Cost wall-clock month window + re-evaluation tick (G3)

- [x] 5.1 Thread the store's injected `Clock` into the cost context (as data — no ambient time in cost).
- [x] 5.2 Compute the workspace cap over the **current UTC calendar month**: month-start = `Clock::now`'s
  UTC month floor → `since_ms` into `workspace_spend_usd(since_ms)` (replace the all-time
  `workspace_spend_usd(&workspace, 0)` at `api/src/server.rs:1310`).
- [x] 5.3 Add the **low-frequency re-evaluation tick** as a **directly-callable** re-evaluation pass (a
  `govern_budget`-per-open-budget-scope sweep): for each scope with an **open budget escalation**, recompute
  spend over the current window (workspace = current-month via `Clock`) and emit `BudgetCleared` (→
  `ResolveCondition`) when under — idempotent (no-op when none open / still over; reuse the existing
  `paused`-guard so no double-emit). The production cadence is driven by the deployed tokio watchdog
  `interval` (`server.rs:2014`), but the re-evaluation **logic is a plain function the tests call directly**.
- [x] 5.4 Tests (virtualized `Clock`, no sleeps — call the re-eval pass directly after advancing
  `FixedClock`, never await the tokio interval): (a) a month roll un-pauses an idle fleet with no new spend;
  (b) a raised cap un-pauses on the next pass; (c) prior-month spend does not count toward the monthly cap;
  (d) the pass is idempotent (no `BudgetCleared` when none open or still over).

## 6. Plan homing (R1/R2) — no float

- [x] 6.1 Edit `v2-specs/_planning/orc-rewrite-high-level-plan.md` §8 to home **activity-log
  retention/compaction** (owner + the O(full-history) boot-cost note from continuity) in Phase 8.
- [x] 6.2 Edit §8 to home the **wire `Seq` u32→u64 widening** (a protocol-hardening item; note the interim
  guard) in Phase 8.

## 7. Validate

- [x] 7.1 `openspec validate close-homeless-backend-gaps --strict` — resolve every issue.
- [x] 7.2 `cargo test --workspace` + `cargo clippy --workspace -- -D warnings`; `pnpm -r build` (wire drift
  gate green); the `no-v1-survivors` gate green.
