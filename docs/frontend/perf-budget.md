# Phase-4 Frontend Perf Budget

> A tracked acceptance figure later frontend changes must not silently blow (design-tokens · "A recorded
> perf budget"). Enforced by [`app/scripts/perf-budget.mjs`](../../app/scripts/perf-budget.mjs)
> (`pnpm --filter @orc/app run perf:size`, run after `vite build`).

## Recorded ceilings (the design-system / tooling layer)

| Asset | Measure | Change-1 baseline | 4a actual | Ceiling |
|-------|---------|-------------------|-----------|---------|
| CSS (`@theme` tokens + generated utilities) | gzip | ~6.2 kB | ~10.3 kB | **12 kB** |
| JS (app shell + `cva` + `lucide-react` + TanStack Router, tree-shaken) | gzip | ~61 kB | ~122 kB | **140 kB** |
| Fonts (self-hosted Inter + JetBrains Mono `woff2` subsets) | raw | ~296 kB | ~296 kB | **600 kB** |

The ceilings carry generous headroom — they exist to flag a regression (an accidental whole-icon-set
import, a CDN font, a utility explosion), not to pin today's exact size.

**Change 4a raised the JS ceiling 90 → 140 kB.** The structural shell adds the one board-justified runtime
dependency, **TanStack Router** (a real route tree the SPA needs — the opposite of the cut TanStack
*Query*; see `add-frontend-shell-routing` + ADR-021), which adds ~30 kB gzip. This is the honest new floor a
justified dependency establishes, recorded here rather than worked around. The app remains a single bundle
(route mains are placeholders); route-split chunk budgets, if needed, arrive when the Phase-5 screens land.

## Recorded decision — hand-port, do not generate

The token pipeline is a **one-time hand-port** of ~30 values from the Design Specification §2–4 (guarded
by the token-parity test), **not** a generator over the throwaway `hifi.css` export. Rationale (the arch
board, unanimous): generating the production design system from a disposable artifact couples it to a
corpse (Speculative Generality); the value set is small and ~90% mechanical; durable fidelity comes from
the parity test against the Spec table plus visual-regression later (change 3). `hifi.css` stays in
`v2-specs/` as a visual reference and is **never imported**.

## What's measured vs. not

- **Measured:** the built CSS (the token layer + on-demand utilities), the JS bundle the design layer
  contributes to (`cva` is ~1 kB; `lucide-react` is per-icon tree-shaken), and the self-hosted font assets.
- **Not yet measured (arrives with the relevant change):** component bundle weight and Storybook build
  size (change 3); route-split chunk budgets (change 4). This budget is the floor those build on.
