# ADR-008: Anti-slop as enforceable typed primitives

- **Status:** Proposed
- **Source of truth:** the design-system capability spec (lands in Phase 4)
- **Supplements:** [high-level plan §5.5](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The design spec's 11 anti-slop rules are aspirational prose; drift is inevitable without enforcement.

## Decision
Make anti-slop an **enforceable contract**: typed primitives + lint rules + visual regression that
make the wrong thing un-typeable or fail CI.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
