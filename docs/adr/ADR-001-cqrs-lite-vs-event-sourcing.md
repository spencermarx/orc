# ADR-001: CQRS-lite vs full event sourcing

- **Status:** Accepted (implemented in Phase 2)
- **Source of truth:** the [`state-store`](../../openspec/specs/state-store/spec.md),
  [`command-seam`](../../openspec/specs/command-seam/spec.md), and
  [`read-projections`](../../openspec/specs/read-projections/spec.md) capability specs
- **Supplements:** [high-level plan §5.3](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The system needs a durable record plus a War-Log / WS-delta source, without the cost and migration
complexity of full event sourcing up front.

## Decision
Adopt **CQRS-lite**: a normalized typed write model as the system of record + an append-only
`activity_log`/outbox table, behind a clean command→event seam. Correctness-critical state lives in
authoritative columns; full event sourcing is an additive upgrade adopted only when a named trigger
forces it.

## Realization (live execution path)
[`complete-live-execution-path`](../../openspec/changes/archive/2026-06-11-complete-live-execution-path/proposal.md) extended the authoritative-column set with the bead's
**provision record**: branch/worktree are resolved by the one identity rule at provision time and
**persisted on the bead row in the same transaction** (`NULL` = not-yet-provisioned, a typed state
that makes merge-before-provision unrepresentable). Every later consumer (launch-cwd, ff-merge/
rebase, the merge-intent journal, reconcile) reads the **record**, never recomputes — the same
record-reality discipline as the merge journal. Schema evolution stayed a versioned step
(`SCHEMA_VERSION` 2 → 3; the project table rebuilt to add the typed `kind` CHECKs).

## Realization (Phase 4 — the read model extended to every UI datum — `add-ui-read-projections`)
The CQRS-lite read side is **extended, not replaced**, under one principle: **every datum a UI surface
renders has a cold-query source AND, where it mutates during a session, a live Fleet-delta source** — a
surface hydrates from a query and stays current by folding deltas (see the ADDED
[`read-projections`](../../openspec/specs/read-projections/spec.md) requirements). The write model and
orchestration are untouched. Concretely (v7 → v8, a versioned step, no data rewrite): new cold queries
(`Cost`/`Plan`/`Roster`/`Dependencies`/`GoalHistory`/`ConditionHistory`/`ProjectConfig`); new live
deltas (`CostUpdated`/`PlanRevised`/`ReviewVerdictReached`); view enrichments (round-bearing
`DomainStatus`, `created_at`, the bead worktree path, goal involve-overrides + gate state, merge state,
the Inbox `cause`); a durable **`goal_outcome`** record (the only new write-model state) backing Goal
History; and a `caused_by` provenance column on `activity_log` (War-Log attribution, **inert to replay**
— a sibling metadata column, so rebuild-equals-incremental still holds; full event sourcing remains the
additive upgrade adopted only when a named trigger forces it). See [ADR-011](ADR-011-wire-resume-monotonic-sequence.md).

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
