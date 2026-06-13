# review-loop Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-3a-orchestration-core. Update Purpose after archive.
## Requirements
### Requirement: Orchestrator-judged review via the parametric protocol
A worker's `WorkerSignal::NeedsReview` SHALL be judged by the **orchestrator** (the engine policy), not by
the reviewer, using the deployed `WorkerSignal`/`SupervisorDirective` protocol. **Dev review is
always-on**; **goal review is opt-in** (its NL hook empty = skip).

#### Scenario: The orchestrator, not the reviewer, decides the verdict
- **WHEN** an engineer signals `NeedsReview` and a reviewer reports its findings
- **THEN** the orchestrator decides `ApproveReview` or `RequestChanges` (the reviewer does not gate the merge)

### Requirement: Bounded review rounds then escalate, idempotently
`RequestChanges` SHALL increment the **authoritative** review-round counter (the Phase-2 `bead_review`
column) and return feedback to the worker; `ApproveReview` SHALL ff-merge (Phase-2) and `SetBeadStatus
(Done)`; reaching the **max rounds** SHALL `EmitCondition(ESCALATION)`. The single-escalation guarantee
SHALL derive from the authoritative round column + the deployed condition-resolution-key idempotency — no
bespoke dedupe state.

#### Scenario: Max rounds escalates exactly once
- **WHEN** review rounds reach the configured maximum without approval
- **THEN** the engine emits an `ESCALATION` condition exactly once (the count read from the authoritative
  column; re-emit suppressed by the deployed condition idempotency), and does not request another round

### Requirement: Directives are delivered to the worker and reset its state
A `SupervisorDirective` SHALL be **delivered to the worker** and reset its state so the loop closes:
`RequestChanges{feedback}` → deliver the feedback to the run (via `SendPrompt`) and reset the bead to
`Building`; `ProvideAnswer{answer}` → deliver the answer, `ResolveCondition` the open QUESTION/BLOCKED, and
resume the worker. A loop that never delivers the directive (leaving the worker idle/awaiting forever) is
a defect.

#### Scenario: Feedback is delivered and the worker resumes
- **WHEN** the orchestrator decides `RequestChanges{feedback}`
- **THEN** the feedback is delivered to the run and the bead returns to `Building` (the worker resumes)
- **AND** a `ProvideAnswer` delivers the answer, resolves the open QUESTION/BLOCKED, and resumes the worker

### Requirement: Goal review gates delivery and re-loops on failure
When **all** of a goal's beads are `Done`, the goal SHALL undergo **goal review** if `[review.goal]` is
configured (else skip straight to Deliver). A goal-review **failure** SHALL spawn **corrective beads** and
return to Dispatch, then re-review; reaching the **max goal-rounds** SHALL `EmitCondition(ESCALATION)`.
Delivery SHALL NOT proceed until goal review passes (or is skipped). A goal whose review fails SHALL never
be left with no defined transition.

#### Scenario: Goal review must pass before delivery; failure re-loops
- **WHEN** all beads are `Done` and goal review is configured
- **THEN** goal review runs before delivery; on failure the engine creates corrective beads and
  re-dispatches (re-reviewing after), and only a pass (or a skip when unconfigured) advances to Deliver
- **AND** exhausting the max goal-rounds emits `ESCALATION` rather than looping or stalling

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

