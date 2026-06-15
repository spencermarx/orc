# ADR-008: Anti-slop as enforceable typed primitives

- **Status:** **Accepted**
- **Source of truth:** [`frontend-architecture-enforcement`](../../openspec/specs/frontend-architecture-enforcement/spec.md) (Phase 4)
- **Supplements:** [phase-4 plan §1.5 R12/F6](../../v2-specs/_planning/phase-4-frontend-plan.md), [high-level plan §5.5](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The design spec's 11 anti-slop rules are aspirational prose; drift is inevitable without enforcement.

## Decision
Make anti-slop an **enforceable contract**: typed primitives + lint rules + visual regression that
make the wrong thing un-typeable or fail CI — keyed on one canonical numbered register, each rule
classified by enforcement tier (typed-primitive | lint | visual-regression | review).

## Realization
The **design-system foundation** change (Phase 4, change 1) landed the **lint tier** (no-raw-color,
green-discipline, no-glow, no-oversized-type, no-mono-everything, no-emoji + the React
`react-hooks`/`jsx-a11y` baseline — CI-gated, proven live by fires-tests), the **`cva` variant
vocabulary seed** for the typed-primitive rules (green-free tones, no saturated fill), and the canonical
register itself ([`docs/frontend/anti-slop-register.md`](../frontend/anti-slop-register.md)). The
**typed-primitive components** and the **visual-regression baselines** extend the contract in change (3)
with the primitives + Storybook (documented in the register, not silently deferred).

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
