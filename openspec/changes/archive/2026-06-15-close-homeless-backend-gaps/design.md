## Context

Final backend-completion pass before Phase 4. A two-auditor sweep (deployed `daemon/*`+`protocol/*` code;
the archived OpenSpec corpus) enumerated every backend gap lacking a future-phase home. This change closes
the load-bearing ones and homes the two ops/protocol ones, so nothing floats into the frontend phase.

## The gap ledger (every homeless backend gap → disposition)

| # | Gap | Disposition | Why |
|---|-----|-------------|-----|
| G1 | No Captain agent provisioned (the board + delivery assume one) | **CLOSE** (lifecycle-engine) | Load-bearing: a deployed spec is unsatisfiable on the live path; autonomy is broken |
| G2 | Project-orchestrator identity undecided | **CLOSE (decide)** | The fold IS the project/root orchestrator (below); the Captain is the agent |
| G3 | Cost monthly window has no wall-clock; no idle re-evaluation | **CLOSE** (cost) | Small, well-understood; the store `Clock` + `since_ms` + `govern_budget` exist |
| G4 | Dead config: `branching` unrouted, `gates.review` unconsumed | **CLOSE** (route / delete) | No-dead-code; direct cutover |
| G5 | Investigate phase: no exit, no findings→Plan | **CLOSE** (lifecycle-engine) | Coupled to G1's rail; small |
| G6 | `RoutedHooks` slice (`bead_creation`/`dev_review_judgment`/`tickets`) resolved + dropped | **CLOSE** (route 2, delete 1) | `bead_creation` is G1-class (deployed `co-planning-board` unsatisfiable: decompose must author beads via the hook, not the empty helper) |
| C1 | `goal.run` clobbered by any goal-inhabitant once a Captain exists | **CLOSE** (lifecycle-engine) | Latent defect that closing G1 surfaces (audit board) — bind by role |
| R1 | activity_log retention/compaction (`state-store` "deferred operational concern") | **HOME → Phase 8** | A scaling/perf mechanism; fits Phase 8 "perf"; continuity flagged the O(full-history) boot cost |
| R2 | wire `Seq` u32 vs persisted i64 widening | **HOME → Phase 8** | A protocol-hardening decision (4B deltas/pair headroom); add a guard, widen later |

**Verified NOT gaps (both sweeps):** the conflict-resolver live spawn (wired on `Diverged{conflict}`); the
goal-review reviewer + the two-tier `Reviewed` producer (M2); `BudgetConfig` lives in `protocol::domain::
cost` (no cross-crate leak); every `EngineEvent`/`EngineCommand` has a live producer/executor; the
`unimplemented!`/`todo!` hits are legit test guards. UI/render seams, hot-reload, the involve-override
carrier, multi-project WS resume, `LaunchKnobs.template` — all already homed (Phase 4–8 or delivered).

## Decisions

- **The fold is the project/root orchestrator; the Captain is the only agent of the tier (G2).** The pure
  engine fold is the deterministic supervisor — it folds the Captain's goal-tier `WorkerSignal`s
  (`NeedsReview`/`Completed`), judges goal review (M2), and drives the rail. The **Captain is an agent**
  because the goal-level work it does is LLM judgment (synthesizing five board members' deliberation into a
  plan — `co-planning-board`). So there is **no `ProjectOrc`/`RootOrc` agent** in v1 (those roles are
  fold-played); the only tier actor to provision is the Captain. This satisfies `lifecycle-engine`'s "both
  tiers from one parametric protocol" on the live path: bead↔captain (engineer dispatch, deployed) and
  captain↔project (the Captain agent ↔ the fold).
- **The Captain is launched at goal entry (G1).** On `GoalCreated`, the fold emits an
  `AgentControl(Launch{inhabits=Goal(goal)})` for `AgentRole::Captain` with the deployed `captain` persona,
  executed by the one live launch path (the fold stays pure — the launch is an emitted command). The run
  binds through `run_binding.role` (already migrated/reconciled/hydrated — continuity's reconcile already
  has a "restore a live captain" arm waiting for a producer), counts against the worker cap, and is
  reaped/re-launched by continuity's rebuild like any run. The Captain inhabits the goal for its lifecycle;
  its signals fold through the deployed `goal_signal`. The e2e's manual captain launch is **deleted**.
- **The rail runs in production (G1/G5).** A goal enters at the rail-start phase and the fold drives it
  through; **Investigate → Plan advances on Scout completion**, and the scout findings seed the board's
  planning input (the investigation becomes the board's context). (Today the rail is exercised only
  piecewise by tests that hardcode a downstream `phase:`.)
- **Cost gets a wall-clock month window (G3).** Thread the store's injected `Clock` into the cost context
  (cost stays a separate bounded context; the clock arrives as data). The workspace cap is computed over
  the **current UTC calendar month** (`since_ms` = month-start), and a **low-frequency re-evaluation tick**
  (reuse the api watchdog `interval`) calls `govern_budget` for scopes with an open budget escalation — so
  a month roll (or a raised cap) emits `BudgetCleared` → `ResolveCondition` with no new spend required.
- **No dead config (G4/G6).** Route the three resolved-but-dropped hooks: `branching` → the branch-naming
  seam (the name is minted store-side at goal/branch creation, so the hook threads onto the
  `CreateGoalBranch` command / naming path, not just op execution); `bead_creation` → decomposition, so
  `CreateBead`s author acceptance criteria from the hook **instead of the deployed empty-acceptance helper**
  (`orchestration/mod.rs:538` — this is the live-path closure of the deployed `co-planning-board` spec);
  `dev_review_judgment` → the dev-review reviewer brief. **Delete** `gates.review`/`ask_before_reviewing`
  (the two binary gates are dispatch+merge; dev review is always-on) and the **`tickets`** hook (v1 has no
  ticketing capability — recorded as intentionally dropped). Direct cutover; the `hooks` slice is seeded to
  consumers, not resolved-and-discarded.
- **`goal.run` is bound by role (C1).** Provisioning a Captain exposes a latent clobber: `goal_signal`
  (`worker.rs:119-129`) sets `goal.run` for **any** `EntityRef::Goal` signal, but four roles inhabit a goal
  (Scout, board roster, Reviewer, Captain). The fix binds `goal.run` **only for the `Captain` role** (via
  `run_binding.role`); other goal-inhabitants fold without rebinding — so delivery always drives the
  Captain, never a stale Scout/reviewer run.

## Risks / Trade-offs

- **Risk:** launching a Captain per goal adds fleet load. *Mitigation:* cap-counted like any run; one
  Captain per active goal is the intended topology.
- **Risk:** the rail running end-to-end in production surfaces phase-transition bugs the piecewise tests
  hid. *Mitigation:* a real-tmux integration test driving a *single* `CreateGoal` through
  Investigate→…→Deliver with a real Captain + board (the e2e that previously hand-launched the Captain
  becomes the true golden path).
- **Risk:** cost wall-clock + a tick are time-dependent. *Mitigation:* virtualized `Clock`; the tick is
  tested by advancing virtual time across a month boundary.

## Migration Plan

Direct cutover. No new store migration expected (the Captain rides existing tables; the cost month-window
is a query/clock change; `gates.review` removal is a config-schema deletion). Any new wire variant regenerates
via `ts-rs` under the drift gates. Plan §8 updated to home retention (R1) + the `Seq` widening (R2).

## Open Questions

- (a) `gates.review` delete vs wire — recommend delete. (b) Cost window UTC-calendar-month vs rolling-30d —
  recommend UTC calendar-month (matches "monthly cap"). (c) One change vs split the Captain tier from the
  ops fixes — recommend one (they share the "close homeless backend gaps" theme and the apply session can
  sequence the Captain tier first).
