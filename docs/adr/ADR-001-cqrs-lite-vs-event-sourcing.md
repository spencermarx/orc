# ADR-001: CQRS-lite vs full event sourcing

- **Status:** Proposed
- **Source of truth:** the `store` capability spec (lands in Phase 2)
- **Supplements:** [high-level plan §5.3](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The system needs a durable record plus a War-Log / WS-delta source, without the cost and migration
complexity of full event sourcing up front.

## Decision
Adopt **CQRS-lite**: a normalized typed write model as the system of record + an append-only
`activity_log`/outbox table, behind a clean command→event seam. Correctness-critical state lives in
authoritative columns; full event sourcing is an additive upgrade adopted only when a named trigger
forces it.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
