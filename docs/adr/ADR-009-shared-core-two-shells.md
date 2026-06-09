# ADR-009: Shared core + two responsive shells

- **Status:** Proposed
- **Source of truth:** the shell capability spec (lands in Phase 4)
- **Supplements:** [high-level plan §5.5](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
Desktop and mobile must share logic without a media-query reflow rewrite.

## Decision
**Shared core + two runtime `LayoutShell`s** selected by breakpoint from day one; the boundary is
drawn in Phase 4 so native mobile (Phase 7) is additive, not a rewrite.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
