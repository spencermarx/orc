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

## Realization (live execution path)
[`complete-live-execution-path`](../../openspec/changes/archive/2026-06-11-complete-live-execution-path/proposal.md) put the cross-system "done" definition on the **live**
path: an executed ff-merge records `merged_sha` through the reconcilable merge journal against the
real repository, so "status `Done` **and** merge recorded" — the input to the `ready` wave — is now
driven end to end, not only at the primitive layer.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
