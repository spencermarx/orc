# ADR-005: Lifecycle phases as data

- **Status:** Proposed
- **Source of truth:** [`domain-model` spec](../../openspec/changes/add-rewrite-phase-0-foundation/specs/domain-model/spec.md)
- **Supplements:** [high-level plan §6](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The design spec calls the 8-phase lifecycle rail "configurable," even though v1 instantiates one
default list.

## Decision
Represent the 8 lifecycle phases as a **configurable data structure**, so adjusting the rail is a data
change rather than edits scattered across the codebase.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
