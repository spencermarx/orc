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

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
