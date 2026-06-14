# Tasks — Phase 3b: Co-planning Architecture Board

> Re-grounded against post-M1/M2/continuity deployed code. **Consume/thread, don't re-add:** the roster
> type (`BoardMember`/`ResolvedConfig.roster`), `PersonaRef::Named` + resolution, `involve_for_moment(Plan)`,
> the `FoundKind::PlanIssue`→PLAN_INVALIDATED→Plan re-entry, `CreateBead`'s detail fields, the live launch
> path + `run_binding.role`. The KEY correction: the PLAN gate is a **durable `GateKind::Plan` withhold**
> (M2's shape), not the pre-M2 condition-only path. `fake-agent` cassettes + virtualized `Clock`; no sleeps.

## 0. Pre-task: fold decomposition (BEFORE board logic — Fowler's call, now more warranted)
- [x] 0.1 Split the ~1721-line `daemon/engine/src/orchestration.rs` into an `orchestration/` module of per-aggregate sub-folds — `{mod, read_model, worker, review, dispatch, merge, delivery, gates, hydration, board(new)}` (the deployed file now also holds **gates-as-data** and **continuity's hydration** — both got their own module) — composed behind the single `EngineEvent` ingress; no public-API/behavior change. The shared core (state structs + safety-net + command builders + helpers) lives in `mod` so each sub-fold, a descendant module, reads it without a field-visibility leak. The existing fold suites prove equivalence (`orchestration_fold` 33 + `restart_continuity` 3 + `live_execution` 11, all green; `clippy -D warnings` clean). `board` lands empty (Fowler's call: split before growing the board aggregate).

> **Board-converged seam (the two forks):** Fork 1 — the Captain's plan crosses on its EXISTING goal
> `WorkerSignal` (NeedsReview/Completed), phase-gated AT THE EDGE in `produce_domain_signal` into a NEW
> engine-internal `EngineEvent::PlanSynthesized{goal,plan}` (edge parses `plan.json`; malformed → an
> `Escalation` condition, never a hang); the fold HOLDS the `Plan` value + OWNS `plan_version`; `Approve`
> gained `plan_version`; decomposition is the edge `DecomposePlan` command (the minted `BeadId` lives at
> the edge). Fork 2 — a fold COUNT `board_members_live` summed into a unified `ready()` active count; a
> dead member is forked AT THE EDGE into `BoardMemberEnded` (decrement, **no escalation**); present clears
> the count + `ReapBoard`; restart reaps panes (`reconcile_live_run`) and re-enters Plan.

## 1. Roster + member sub-sessions
- [x] 1.1 **Consume the deployed roster slice** (`ResolvedConfig.roster`) — stored on `Inner.rosters` at config resolution; each member's persona rides **`PersonaRef::Named`** on the live launch path. 3b defines no roster type.
- [x] 1.2 **Own the default-five fallback** (`default_board()` in the `LaunchRoster` edge executor) + **authored** `personas/{lead-architect,principal-eng,security,data}.md` (+ the Captain's Plan-synthesis section).
- [x] 1.3 Launch each member as a `BoardMember` run (role recorded in `run_binding.role`) via the deployed `launch_run` path.

## 2. LaunchSpec (direct-cutover migration) + planning input modes
- [x] 2.1 Migrated `launch_on_entry: Option<AgentRole>` → **`LaunchSpec::{None|Role(AgentRole)|Roster}`** (+ `LaunchSpecTag`/`ALL`) at the two call sites + the `on_enter_phase` consumer; Plan carries `Roster` → emits `EngineCommand::LaunchRoster` (no `if phase==Plan` branch).
- [ ] 2.2 **Mode** `PlanMode::{Draft|Extend|Critique}` is on the `Plan` value; the edge delivers a generic deliberation kickoff. **Remaining:** auto-detect the mode from the goal input + deliver the direction/pasted-plan *seed* (vs the generic kickoff).

## 3. Deliberation (one bounded critique round → Captain synthesis) + cap accounting
- [x] 3.1 The protocol rides the existing `WorkerSignal` + health (no new `DomainSignal` arm): the board launches via `LaunchRoster`; the **Captain** synthesizes (persona-instructed: one round → write `plan.json` → `NeedsReview`); the edge presents → `PlanSynthesized`.
- [x] 3.2 **Termination under failure**: a Dead `BoardMember` is forked at the edge into `BoardMemberEnded` (excluded, no escalation); the present clears the count regardless — the Plan phase never hangs.
- [x] 3.3 **Worker-cap accounting**: `dispatch::active_runs` is now the **unified** count (engineers + `board_members_live` across the project's goals); `LaunchRoster` admits `min(roster, board_launch_budget)`. Fold tests assert the cap + exclusion. *(Cassette edge tests are §6 follow-up.)*

## 4. Plan artifacts (one value) + the durable Plan gate
- [x] 4.1 **`plan.json` = THE versioned value; `plan.md` = `render(value)`**, written at `{project}/.orc/goals/<goal_id>/` via the typed **`EngineCommand::PlanArtifact{goal, plan}`** edge effect (no fold I/O); decision points included.
- [x] 4.2 **`EngineEvent::PlanEdited{goal, plan}`** + its fold handler (re-spin to a new version, no release) are deployed. **Remaining (Phase-4 UI):** the named user-edit *endpoint* that produces it (hash-guarded vs Orc's own write).
- [x] 4.3 **The PLAN gate = a `GateKind::Plan` withhold**: `GateKind` gained `Plan` (→5; `paired_condition=PlanReview`); the present withholds it when `involve_for_moment(Plan)` pauses (rides M2's table, no migration); involve-off → decompose + Dispatch. The deployed condition-only Plan-entry emit is **deleted**; the generic `Approve` release resolves PLAN_REVIEW (no bespoke `PlanApproved`).

## 5. The co-planning loop + re-entry + restart recovery
- [x] 5.1 Feedback (a fresh Captain `PlanSynthesized`, or a `PlanEdited`) re-spins → a **new version**; does **not** release the Plan gate.
- [x] 5.2 **`Approve{on=goal, plan_version}`** rejects a stale version (pure-fold guard) → the generic release resolves PLAN_REVIEW → `DecomposePlan` materializes the graph at the edge (`CreateBead` with **real** description/acceptance + `AddBeadDependency` by plan-local key→minted id) → Dispatch. *(The routed `bead_creation` hook shapes `plan.json` at synthesis; the fold parses nothing.)*
- [x] 5.3 **Re-entrancy**: the deployed `FoundKind::PlanIssue`→`PLAN_INVALIDATED`→`SetGoalPhase(Plan)` re-fires `LaunchSpec::Roster` → the same launch/present/gate loop.
- [x] 5.4 **Restart recovery**: `reconcile_live_run` reaps live `BoardMember` panes (no posture restored); the durable `phase=Plan` re-enters; board state is not persisted (the plan VALUE is rehydrated from `plan.json` only when a withheld `GateKind::Plan` survives — `restore_withheld_plans`).

## 6. Wire + validation
- [x] 6.1 Wire variants landed: `Plan`/`PlanMode` + bindings + `GateKind::Plan` + `Approve.plan_version` (Commit A, ts-rs regen + drift/round-trip/never-default green); `LaunchSpec`/`LaunchSpecTag` + the engine-internal `EngineEvent`/`EngineCommand` board variants (off `EventKind`/the wire).
- [x] 6.2 `openspec validate add-rewrite-phase-3b-co-planning-board --strict` ✓; `cargo fmt --check` + `clippy -D warnings` clean; all lanes + gates green. The **cassette edge integration test** `the_co_planning_board_presents_a_plan_gate_and_decomposes_on_approval` drives the full state machine on real tmux: Plan entry launches the board roster, the Captain (a launched run) signals after writing `plan.json`, the present withholds the durable `GateKind::Plan` gate (surfacing `PLAN_REVIEW`), and `Approve{version}` releases it + decomposes into a bead carrying the plan's real acceptance criteria.
- [ ] 6.3 Add a numbered ADR for the board deliberation/state machine to the §17 register; link the 3b spec. (No store migration — the Plan gate rides M2's `withheld_gate` table; the plan VALUE is durable on disk, not a column.)
