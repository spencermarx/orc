# review-loop Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-3a-orchestration-core. Update Purpose after archive.
## Requirements
### Requirement: Orchestrator-judged review via the parametric protocol
Review SHALL remain orchestrator-judged via the parametric protocol, and the reviewer's **verdict SHALL reach
the wire** as a `ReviewVerdictReached` Fleet event carrying the `ReviewVerdict` (`Approved |
ChangesRequested{feedback}`) and the round, so the Session surface renders the verdict line. Today
`ReviewVerdict` is an internal marker payload that never crosses the wire; this requirement projects it as a
typed delta (the `EventKind` arm + companion `*Tag`/`ALL` + `ts-rs` regen are owned by `wire-protocol`).

#### Scenario: A changes-requested verdict reaches the Session
- **WHEN** a reviewer returns `ChangesRequested{feedback}` in round 1
- **THEN** a `ReviewVerdictReached` delta carries the verdict + round, and the Session renders the verdict line
  with the feedback

### Requirement: Bounded review rounds then escalate, idempotently
Review rounds SHALL remain bounded (then escalate idempotently), and the **current round SHALL no longer be
erased before it reaches the UI**: the review round is a datum the operator sees ("REVIEWING · R2"). The
authoritative round columns (`bead_review.round`, `goal_review.round`) already exist and are read in the
review fold; this requirement removes the erasure so the round is projected. (The concrete view/wire shape —
`BeadView.status` becoming the round-bearing `DomainStatus`, and the goal review round on `GoalView` — is
owned by `read-projections` / `wire-protocol`; this requirement owns the semantic that the round is
surfaced, not the field layout.)

#### Scenario: A bead in round 2 surfaces its round
- **WHEN** a bead is in review round 2
- **THEN** the round is carried through to the projection (no erasure) and the UI can render "REVIEWING · R2"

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

