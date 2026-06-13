# Change: The goal-review gate + durable gates-as-data (M2)

## Why

Post-M1, the deployed engine emits `GOAL_REVIEW` on Review-phase entry but it is a **non-blocking FYI**:
`goal_reviewed: Approved → SetGoalPhase(Deliver)` unconditionally — nothing waits for the human's
`GoalReviewApproved`. The config side is **already deployed** (`involve_in_goal_review: InvolveGate` with
its per-goal `InvolveOverrides.goal_review` carrier, loaded three-tier — this change *consumes* it, it
does not add it). What is missing is the **fold semantics** — and a re-audit against the post-M1 code
surfaced four adjacent holes this change must own to be coherent:

1. **Gate state is not durable.** The merge-gate withhold is an in-memory bool with **no condition, no
   event, no column** — after a daemon restart the bead sits in `Reviewing` forever and `Approve{on}` is a
   no-op (the "unanswered gate" class). `add-restart-and-resume-continuity` rebuilds *from* durable
   records; **this change creates the durable gate record** it consumes.
2. **The dispatch gate is unwired.** `gates.dispatch` (default `Ask`!) is never consulted — `ready()`
   dispatches without a gate, leaving the deployed `approval-and-safety` "Approve dispatch" requirement
   unimplemented.
3. **The goal-tier verdict path is dead live.** The Review-phase reviewer inhabits the **Goal**, but
   `apply_spawn` binds `bound_round` only for `(Reviewer, Bead)` → the goal reviewer's verdict is
   **warn-dropped** (NULL bound round). `goal_reviewed` is reachable only in tests.
4. **Conditions leak on release.** Nothing ever resolves the open `DELIVERY` condition
   (`execute_delivery` leaves it open forever); the same leak would recur for `GOAL_REVIEW`.

## What Changes

- **`review-loop`** (deployed) — ADD: the **GOAL_REVIEW blocking involve gate** (route via a new
  `InvolveMoment::GoalReview` + the deployed `involve_gate(override, default)` resolution — per-goal
  override beats the project default; **replacing** the unconditional standing-condition emit, which is
  **deleted** in this change); Deliver waits for `GoalReviewApproved` when involved, composed with the
  reviewer-verdict path (one emit, no double-advance). ADD: the **durable goal-review round** — an
  authoritative goal-round record incremented on the **non-Review → Review `GoalPhaseSet` transition**
  (mirroring the bead rule; the `max_goal_rounds` comparison re-based to it), with the **goal-tier
  verdict binding**: `apply_spawn` binds `(Reviewer, Goal)` → the goal's authoritative round, and the
  producer's staleness check covers goals — verdicts round-bound + stale-droppable at **both** tiers.
- **`approval-and-safety`** (deployed) — ADD: **gates are data, durable, with one release discipline**:
  the per-gate booleans (exactly two exist: `awaiting_merge_approval`, `delivery_pending`) are replaced by
  one **`withheld (GateKind, EntityRef)`** collection persisted as an **authoritative record through the
  transactional seam** (`WithholdGate`/`ReleaseGate` entity-commands + paired activity events — the same
  discipline as conditions), so a withheld gate **survives a daemon restart**. `GateKind = Dispatch |
  Merge | GoalReview | Delivery` (Plan's withhold is 3b's to wire; 3c adds its budget consultation on this
  shape — neither adds a boolean). **The dispatch gate is wired** into `ready()` (closing the deployed
  Approve-dispatch requirement). The **generic release** (`EngineEvent::Approve{on}`) releases the
  matching withheld gate — **at most one withheld gate per entity** (an enforced invariant) — and
  **resolves the gate's paired condition** via its descriptor's `AutoResolveTrigger` (fixing the deployed
  DELIVERY-stays-open leak). The involve-gate lookup becomes one exhaustive `involve_gate(moment)`
  accessor.
- **Routed goal-review hooks get their owner**: the Review-entry reviewer launches with
  `config.goal_review` as its **kickoff** (the goal-tier analog of the dev `review_brief` — today it
  launches with `kickoff: None` and a real reviewer would park); `goal_review_feedback` routes into the
  corrective-bead brief; `goal_review_judgment` routes to the goal reviewer (all verbatim, never parsed).

## Impact

- **Deployed specs extended (ADDED):** `review-loop`, `approval-and-safety`.
- **Implementation:** `daemon/engine` (`InvolveMoment::GoalReview` + the accessor; the `withheld`
  collection replacing the two booleans — direct cutover; `ready()` consults the dispatch gate; the
  generic release + paired-condition resolve; the goal-round fold reads the durable record; the dead
  standing arm deleted; the stale `EngineEvent::Approve` doc fixed); `daemon/store` (the goal-round +
  withheld-gate records via a versioned-step migration; `apply_spawn` binds `(Reviewer, Goal)` → goal
  round); `daemon/api` (the producer's goal-tier staleness check; the goal-review kickoff/feedback/
  judgment hook routing); **`protocol`** — **new wire variants** (`WithholdGate`/`ReleaseGate` commands +
  events; companion `*Tag`+`ALL`; `ts-rs` + drift gates). *(The earlier "no new wire types" claim was
  written pre-audit and is withdrawn — gate durability requires the command/event pair.)*
- **Consumes (deployed):** `involve_in_goal_review` + `InvolveOverrides.goal_review` +
  `RoutedHooks.goal_review_*` (config-resolution); `EngineEvent::Approve`/`Resume` producers
  (command-seam); the goal-tier verdict persona clause (agent-domain-signals).
- **Sequencing:** **`add-restart-and-resume-continuity` depends on this change** (it rebuilds the withheld
  gates + goal rounds from the durable records created here) — M2 → continuity → 3b. Parallel-safe with
  nothing else pending.
- **Out of scope:** the Plan gate's withhold (3b), the budget gate consultation (3c), all UI (Phase 4–5).
