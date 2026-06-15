## MODIFIED Requirements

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
