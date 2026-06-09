# ADR-012: Layered React (render/logic separation) + Storybook-first

- **Status:** Proposed
- **Source of truth:** the app capability spec (lands in Phase 4)
- **Supplements:** [high-level plan §5.5](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
Mixing rendering with business logic makes components untestable headlessly and hard to reuse.

## Decision
Layer the frontend **view / hooks / domain / data-access gateways**; presentational components are
pure functions of props and are **verified in Storybook before being wired** to live data.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
