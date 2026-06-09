# ADR-004: Parametric supervised-worker protocol

- **Status:** Proposed
- **Source of truth:** [`domain-model` spec](../../openspec/changes/add-rewrite-phase-0-foundation/specs/domain-model/spec.md)
- **Supplements:** [high-level plan §6](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The engineer↔captain protocol and the captain↔project protocol are the same shape; duplicating them
invites shotgun surgery on every protocol change.

## Decision
Model the supervised-worker protocol **once** as a parametric definition and **instantiate it per
tier**, so a change applies to both tiers from a single source.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
