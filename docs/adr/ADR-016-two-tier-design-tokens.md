# ADR-016: Two-tier, dark-only, hand-ported design tokens (structural green-discipline)

- **Status:** **Accepted**
- **Source of truth:** [`design-tokens`](../../openspec/specs/design-tokens/spec.md) (Phase 4, change 1 — the design-system foundation)
- **Supplements:** [phase-4 plan §1.5 F1/F4](../../v2-specs/_planning/phase-4-frontend-plan.md), [high-level plan §5.5](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The design system's `@theme` could be **generated** from the throwaway `hifi.css` export (coupling the
production system to an artifact we delete), or **flattened to one tier** (forcing a library-wide
find-replace when a light theme arrives). The arch board flagged the token-tier structure as the
highest-rework-risk decision of Phase 4.

## Decision
Hand-port a **two-tier** Tailwind v4 `@theme`: a raw palette tier (`--palette-*`, generates no
utilities) and a semantic role tier (`--color-*`/`--text-*`/`--radius-*`/`--animate-*`) that components
reference exclusively. **Dark-only**, with `@custom-variant dark` as the reserved Phase-8 light seam (a
light theme is an additive role remap, not a rewrite). **Green is reachable only through role-doors**
(`--color-live` / `--color-primary-action` / `--color-stream-success` / `--color-phase-active`) and the
`cva` tone axis has no green codomain — green-discipline is structural, not a convention. Fidelity is
guarded by a token-parity test against the Design Specification §2–4 (the durable SoT; `hifi.css` is
never imported).

## Realization
Landed in the **design-system foundation** change (Phase 4, change 1): the complete role tier (a named
token per `RunState`/`AwaitingKind`/`DomainStatusKind`/`ConditionKind`/`ConditionCause`/`CostFigure`
variant), self-hosted fonts, the parity + purity tests, and the perf budget. The `satisfies
Record<Enum, Token>` Domain maps that consume these tokens land in change (2); the light theme is Phase 8.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
