# Tasks — Make GOAL_REVIEW a blocking human involve-gate

> Corrects the toothless deployed behavior (GOAL_REVIEW emitted on Review entry but gating nothing). Pure-
> fold policy + one config field; no new wire types. Real-collaborator engine tests; no sleeps. The field
> is loaded by `add-config-resolution`.

## 1. The involve gate
- [ ] 1.1 Consume **`involve_in_goal_review: InvolveGate`** (the field + `.orc/config` loading are added by `add-config-resolution`'s complete field set; same polarity as `involve_in_plan`/`involve_in_delivery`: empty/`always` → pause, `never` → proceed).
- [ ] 1.2 Add **`InvolveMoment::GoalReview`** and set `PhaseAction::for_phase(Review).involve` so `GoalReview` routes through the **involve arm** when the gate pauses — **replacing** the current unconditional standing-condition emit (no double-emit).
- [ ] 1.3 **Gate Review→Deliver**: when involved, Deliver waits for `GoalReviewApproved`; compose with the orchestrator's reviewer-verdict path so both clear (no double-advance); when `never`, the reviewer verdict advances as today.
- [ ] 1.4 **Delete the dead arm**: the now-unreachable unconditional standing-condition emit for Review goes in this change (direct cutover — no second emit mechanism).

## 2. Gates-as-data (board-mandated decomplecting)
- [ ] 2.1 Replace the per-gate booleans (`awaiting_merge_approval`, `delivery_pending`, the goal-review composition, the budget flag) with **one `withheld: (GateKind, EntityRef)` collection** + one generic release keyed by `EngineEvent::Approve{on}` — adding this gate *removes* state-shapes.
- [ ] 2.2 One exhaustive **`involve_gate(moment) → &InvolveGate`** accessor; `on_enter_phase` consults it generically (no per-moment match arms).
- [ ] 2.3 **Durable goal-review round**: persist the counter (column or accreting log event the fold reads back) — the same treatment as the bead round; a restart cannot un-bound the loop.

## 3. Validation
- [ ] 3.1 Table-driven fold tests: involve-pause → one GOAL_REVIEW + Deliver blocked until `GoalReviewApproved`; `never` → reviewer verdict advances; goal-review hook absent → no Review phase (unchanged); generic gate release for every GateKind; round survives restart.
- [ ] 3.2 `openspec validate add-goal-review-gate --strict`; `cargo fmt --check` + `clippy -D warnings`; engine lane + gates green.
