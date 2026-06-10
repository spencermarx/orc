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

