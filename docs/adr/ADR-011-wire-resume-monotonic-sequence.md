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

## Realization (per-`(project, topic)` resume — `add-restart-and-resume-continuity`)
The sequence is **per-`(project, topic)`** end to end: `Subscribe`/`Snapshot`/`Delta`/`Unsubscribe`
carry a mandatory **`project` scope** (a subscription is one per pair, each with its own `from`), so a
multi-project client demuxes two projects' independent sequence spaces off each delta — the deployed
resume had satisfied only the hardcoded system project. Honored against the durable per-`(project,
topic)` cursor table, a reconnect (and a **daemon restart**) resumes every subscribed project's stream
with no gap or duplicate; the server's per-connection bookkeeping is keyed per pair (the single scalar
cursor is retired — direct cutover). The persisted `Seq` is `i64`, the wire `Seq` `u32`; the boundary
cast at the wire edge is a recorded v1 decision (4B deltas/pair). See the MODIFIED
[`wire-protocol`](../../openspec/specs/wire-protocol/spec.md) requirement "Subscriptions with monotonic
resume".

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
