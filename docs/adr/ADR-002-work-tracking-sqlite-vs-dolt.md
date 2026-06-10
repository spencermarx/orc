# ADR-002: Work-tracking in SQLite vs Dolt

- **Status:** Accepted (implemented in Phase 2)
- **Source of truth:** the [`work-tracking`](../../openspec/specs/work-tracking/spec.md) capability spec
- **Supplements:** [high-level plan §5.3](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
A read-only Dolt mirror would reintroduce the cross-store staleness this rewrite exists to kill, and
Dolt's cell-merge solves a problem Orc does not have (it branches *source*, not bead-state).

## Decision
**Absorb work-items into SQLite; drop Dolt.** The dependency graph + `ready` query are small pure-data
algorithms, kept behind a `WorkTracking` trait with SQLite as the shipped default.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
