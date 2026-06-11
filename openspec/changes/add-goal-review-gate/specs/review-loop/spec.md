## ADDED Requirements

### Requirement: GOAL_REVIEW is a blocking human involve-gate
The engine SHALL route `GOAL_REVIEW` through the **involve arm** (a blocking needs-you gate; auto-resolves
on `GoalReviewApproved`) **instead of** the unconditional standing-condition emit **when** goal review runs
and the per-goal `involve_in_goal_review` gate **pauses** (empty/`always` — matching the deployed plan/
delivery involve-gate polarity), and Deliver SHALL NOT proceed until the human resolves it. When the gate is
`never`, the Review→Deliver transition proceeds on the orchestrator's reviewer-verdict path with no human
pause. The human approval and the reviewer-verdict path SHALL be **composed** — when the human is involved,
both must clear before Deliver — so there is exactly **one** `GOAL_REVIEW` emit and no double-advance.

#### Scenario: Involve-on blocks Deliver until the human approves; never proceeds
- **WHEN** goal review runs with `involve_in_goal_review` pausing (empty/`always`)
- **THEN** `GOAL_REVIEW` is emitted once via the involve arm and Deliver waits for `GoalReviewApproved`
- **AND** with the gate `never`, no human pause occurs and Deliver advances on the reviewer's approved verdict

### Requirement: Gates are data — one withheld-gate discipline
Withheld gates SHALL be modeled **as data, mirroring conditions-as-data**: one
`withheld: (GateKind, EntityRef)` collection (GateKind = Dispatch | Merge | GoalReview | Delivery | …)
with **one** open/release discipline — `EngineEvent::Approve{on}` releases the matching withheld gate
generically, keyed like condition resolution. The per-gate boolean accretion (`awaiting_merge_approval`,
`delivery_pending`, a goal-review composed flag, a budget flag…) SHALL be replaced by this single shape in
the same change (direct cutover — adding this gate **removes** state-shapes, not adds a fourth boolean).
The involve-gate lookup SHALL be one exhaustive accessor (`involve_gate(moment) → &InvolveGate`), not a
per-moment match arm; and the now-unreachable unconditional standing-condition emit for Review SHALL be
**deleted in this change** (no dead second emit mechanism).

#### Scenario: One release discipline for every gate
- **WHEN** any gate (merge, goal-review, delivery) is withheld and the human sends `Approve{on}`
- **THEN** the matching `(GateKind, EntityRef)` entry releases through the one discipline — no per-gate
  boolean, no bespoke release path — and the dead standing-condition arm for Review is gone

### Requirement: The goal-review round is durable
The goal-review round counter SHALL be **authoritative and durable** — the same treatment as the deployed
bead round (`bead_review` column): persisted (a column or an accreting activity-log event the fold reads
back), never an in-memory fold-local counter — so "max goal-rounds → ESCALATION" survives a daemon
restart unweakened.

#### Scenario: A restart cannot un-bound the goal-review loop
- **WHEN** a goal is at round N of goal review and the daemon restarts
- **THEN** the rebuilt state still knows round N (from the durable record), and the max-rounds escalation
  fires at the configured bound, not at N + max
