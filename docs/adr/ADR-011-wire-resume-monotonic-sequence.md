# ADR-011: Wire reconnect/resume + per-topic monotonic sequence + projection versioning

- **Status:** Accepted (decided in Phase 0; the durable sequence + projection versioning landed in Phase 2)
- **Source of truth:** the [`wire-protocol`](../../openspec/specs/wire-protocol/spec.md) spec, with the
  durable total order + cursor in [`state-store`](../../openspec/specs/state-store/spec.md) and projection
  versioning in [`read-projections`](../../openspec/specs/read-projections/spec.md)
- **Supplements:** [high-level plan §5.4](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The UI promises live truth and must survive reconnects without losing or duplicating deltas.

## Decision
Subscriptions deliver snapshot-then-delta ordered by a **per-topic monotonic sequence** that doubles
as the **resume cursor**; the wire is generated from the domain model via ts-rs and guarded by a drift
gate + round-trip + `never`-default tests.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
