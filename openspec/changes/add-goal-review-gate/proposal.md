# Change: Make GOAL_REVIEW a blocking human involve-gate

## Why

The deployed engine **already emits** `GOAL_REVIEW` on Review-phase entry (the standing-condition arm:
`PhaseAction::for_phase(Review)` carries `condition: Some(GoalReview)`), and it auto-resolves on
`GoalReviewApproved`. But it is a **non-blocking FYI**: the Review→Deliver transition is driven by the
**orchestrator's reviewer verdict** (`goal_reviewed: Approved → SetGoalPhase(Deliver)`), and **nothing
waits for the human's `GoalReviewApproved`**. So a human who wants to review the completed goal before it
ships has **no gate** — the §7 "no unanswered gate" hole, the goal-level analog of the deployed
`PLAN_REVIEW` plan gate. (The prior framing of this change — "nobody emits `GOAL_REVIEW`" — was wrong; it
is emitted, just toothless.)

There is also **no `involve_in_goal_review` config**: `OrchestrationConfig` has `involve_in_plan` /
`involve_in_delivery` but no goal-review involve gate, and `Review`'s `PhaseAction.involve` is `None`.

## What Changes

- **`review-loop`** (deployed) — ADD the engine **semantics**: add `InvolveMoment::GoalReview` and set
  `PhaseAction::for_phase(Review).involve` so that, when goal review runs and the `involve_in_goal_review`
  gate **pauses**, the Review phase routes `GOAL_REVIEW` through the **involve arm** (replacing today's
  unconditional standing-condition emit), and Deliver SHALL NOT proceed until **either** the human resolves
  it (`GoalReviewApproved`) **or** — when the gate is `never` — the orchestrator's reviewer-verdict path
  advances. The human approval and the reviewer-verdict path are **composed** (both clear when the human is
  involved), so there is no double-advance and no double-emit.

*(The `involve_in_goal_review: InvolveGate` **field** itself — its `.orc/config` schema + loading, same
polarity as the deployed plan/delivery involve gates: empty/`always` → pause, `never` → proceed — is owned
by `add-config-resolution`'s complete field set. This change consumes it and adds the routing/gating
semantics, so it **depends on** `add-config-resolution`.)*

## Impact

- **Deployed spec extended (ADDED requirement):** `review-loop`. **Config:** `involve_in_goal_review` is a
  new typed field owned by `add-config-resolution`'s `.orc/config` schema (this change adds the field +
  its gate semantics; the loader is config-resolution's).
- **Implementation:** `daemon/engine` — add `involve_in_goal_review: InvolveGate` to `OrchestrationConfig`;
  add `InvolveMoment::GoalReview` and set `PhaseAction::for_phase(Review).involve` so `GoalReview` routes
  through the **involve arm** (not the standing-condition arm) when the gate pauses; gate the
  Review→Deliver transition on `GoalReviewApproved` when involved. **No new wire types** (`GoalReview`/
  `GoalReviewApproved` are deployed).
- **Depends on:** `add-config-resolution` (the `involve_in_goal_review` field is loaded there). **Out of
  scope:** rendering the Inbox/gate (Phase 4–5).
