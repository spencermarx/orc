# ADR-007: Cost as a bounded context

- **Status:** Proposed
- **Source of truth:** the `cost` capability spec (lands in Phase 3)
- **Supplements:** [high-level plan §5.3](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
Cost telemetry has its own grain, idempotency, and availability semantics that should not leak into
the core engine.

## Decision
Keep cost as its **own bounded context** (`cost/`): a `session → bead → goal` FK rollup chain,
restart-idempotent ingestion, and availability typed as a `Known | Estimated | Unavailable` union.

## Seam (config resolution — M1)
The context's **budget inputs now exist**: the
[`config-resolution` spec](../../openspec/specs/config-resolution/spec.md) defines the
`BudgetConfig` slice (the workspace monthly cap — root-tier-only — per-project caps, the alert
threshold), produced by the one `.orc/config` loader. Phase 3c consumes this slice; it never grows
its own loader.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
