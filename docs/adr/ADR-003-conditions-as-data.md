# ADR-003: Conditions as data-driven descriptors

- **Status:** Proposed
- **Source of truth:** [`domain-model` spec](../../openspec/changes/add-rewrite-phase-0-foundation/specs/domain-model/spec.md)
- **Supplements:** [high-level plan §6](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The 9 conditions otherwise require ~7 coordinated edits across emitter, projection, and UI each time
one is added or changed.

## Decision
Express each condition as a **data-driven descriptor** carrying `{needs_you, auto_resolve_on, KIND
label, routing}`, consumed generically — adding a condition is a data change, not scattered branching.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
