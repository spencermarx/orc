# ADR-014: Direct-cutover discipline + the no-v1-survivors CI gate

- **Status:** Accepted (decided in Phase 0)
- **Source of truth:** [`clean-slate-cutover` spec](../../openspec/changes/add-rewrite-phase-0-foundation/specs/clean-slate-cutover/spec.md)
- **Supplements:** [high-level plan §1.1](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
A full rewrite must leave nothing of the old system behind — no dead code, dirs, docs, or stubs.

## Decision
**Delete-in-the-same-change** with no compat surface; docs are rewritten, not annotated. A
`no-v1-survivors` CI gate fails the build on any retired v1 path, the bash CLI, a `packages/*` stub,
a surviving v1 spec dir, or any `v2`-named product artifact (the `v2-specs/` staging is exempt).

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
