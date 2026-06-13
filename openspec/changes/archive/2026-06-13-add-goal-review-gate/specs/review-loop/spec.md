## ADDED Requirements

### Requirement: GOAL_REVIEW is a blocking human involve-gate
The engine SHALL route `GOAL_REVIEW` through the **involve arm** (a blocking needs-you gate; auto-resolves
on `GoalReviewApproved`) **instead of** the unconditional standing-condition emit (which is **deleted** in
this change — no dead second emit mechanism) **when** goal review runs and the gate pauses — resolved via
the **deployed** `involve_gate(per-goal override, project default)` over the deployed
`involve_in_goal_review`/`InvolveOverrides.goal_review` (this change consumes the config; it does not add
it; polarity as deployed: empty/`always` → pause, `never` → proceed). Deliver SHALL NOT proceed until the
human resolves it; when `never`, the reviewer-verdict path advances with no human pause. The human approval
and the reviewer-verdict path SHALL be **composed** — both clear when the human is involved — with exactly
**one** `GOAL_REVIEW` emit and no double-advance.

#### Scenario: Involve-on blocks Deliver until the human approves; never proceeds; override wins
- **WHEN** goal review runs with the resolved gate pausing (per-goal override, else project default)
- **THEN** `GOAL_REVIEW` is emitted once via the involve arm and Deliver waits for `GoalReviewApproved`
- **AND** with the gate `never`, no human pause occurs and Deliver advances on the reviewer's approved verdict

### Requirement: The goal-review round is durable and binds the goal-tier verdict
The goal-review round SHALL be **authoritative and durable** — incremented on the **non-Review → Review
`GoalPhaseSet` transition** (mirroring the deployed bead rule; the `max_goal_rounds` escalation comparison
re-based to this counting) — never an in-memory fold-local counter, so the bound survives a daemon
restart. `apply_spawn` SHALL bind **`(Reviewer, EntityRef::Goal)` → the goal's authoritative round** (the
goal-tier analog of the deployed bead `bound_round`), and the verdict producer's staleness check SHALL
cover goals — so goal-tier verdicts are round-bound, stale-droppable, and **reach the fold live** (today
the goal reviewer's verdict is warn-dropped on a NULL bound round; `goal_reviewed` is reachable only in
tests).

#### Scenario: A goal-tier review round closes live and survives restart
- **WHEN** a goal enters Review (round recorded durably; the reviewer spawn bound to it) and the daemon
  restarts before the verdict arrives
- **THEN** the rebuilt state knows the round, the reviewer's verdict is produced with its bound round and
  folds live (not warn-dropped), a stale-round goal verdict is dropped, and `max_goal_rounds` escalates at
  the configured bound — not at N + max

### Requirement: The goal-review hooks are routed to their consumers
The Review-entry goal reviewer SHALL be launched with the routed **`config.goal_review`** instructions as
its **kickoff** (the goal-tier analog of the dev `review_brief` — never `kickoff: None`, which parks a
real reviewer at its prompt); **`goal_review_feedback`** SHALL route into the corrective-bead brief on a
ChangesRequested goal verdict; **`goal_review_judgment`** SHALL route to the goal reviewer's brief — all
verbatim, never parsed (the control-plane stance; these deployed `RoutedHooks` name this change as their
owner).

#### Scenario: The goal reviewer receives its instructions; feedback reaches the corrective beads
- **WHEN** a goal enters Review with `[review.goal]` instructions configured, and later its verdict is
  ChangesRequested
- **THEN** the reviewer launches with the routed instructions + judgment hook as its kickoff (it does not
  park), and the corrective-bead brief carries the routed feedback hook
