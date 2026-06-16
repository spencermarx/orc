# ADR-012: Layered React (render/logic separation) + Storybook-first

- **Status:** **Accepted** *(render/logic seam + Storybook-first verification realized in Phase 4 change 3a; the hooks layer populates in 3b)*
- **Source of truth:** [`frontend-architecture-enforcement`](../../openspec/specs/frontend-architecture-enforcement/spec.md) (the four-layer boundaries; Phase 4)
- **Supplements:** [phase-4 plan §1.5 R13/sequencing](../../v2-specs/_planning/phase-4-frontend-plan.md), [high-level plan §5.5](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
Mixing rendering with business logic makes components untestable headlessly and hard to reuse.

## Decision
Layer the frontend **view / hooks / domain / data-access gateways**; presentational components are
pure functions of props and are **verified in Storybook before being wired** to live data.

## Realization
The **design-system foundation** change (Phase 4, change 1) scaffolded the four-layer folder skeleton +
path aliases and made the boundaries enforceable via **`dependency-cruiser`** (`domain ⊀
react/@tanstack/gateway`; `view → domain types only`; `gateway` the sole `@orc/protocol`-value
importer), **proven live by negative-fixture tests** for every rule. The **Domain + gateway change**
(Phase 4, change 2;
[`frontend-domain`](../../openspec/specs/frontend-domain/spec.md) +
[`frontend-gateway`](../../openspec/specs/frontend-gateway/spec.md)) then **populated** the two headless
layers — pure-TS total functions over the wire enums and the anti-corruption gateway (transport + pure
fold + framework-agnostic observable), both React-free and still clean under the same boundary gate. The
**view layer** then landed in **change 3a** ([`frontend-view-primitives`](../../openspec/specs/frontend-view-primitives/spec.md)):
the props-only primitive library, proven via **Storybook + visual-regression** (in-repo pixel baselines)
+ axe/RTL — the render/logic seam is now mechanically enforced (a primitive that can't be told its whole
story via props on a fixture has logic it shouldn't). Only the **hooks** layer remains, populating in 3b
(`useSyncExternalStore` over the gateway → TanStack passive cache + Zustand). The loop is established.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
