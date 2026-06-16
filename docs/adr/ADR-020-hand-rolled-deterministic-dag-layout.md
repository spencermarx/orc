# ADR-020: The dependency-graph DAG is a hand-rolled deterministic pure module — buy nothing

- **Status:** **Accepted**
- **Source of truth:** [`frontend-dependency-graph`](../../openspec/specs/frontend-dependency-graph/spec.md) (Phase 4, change 3c — the §17.2 dependency-graph DAG)
- **Supplements / extends:** [ADR-012](ADR-012-layered-react-storybook-first.md) (layered React + Storybook-first — the DAG is another hooks-owned pure module + a props-only, VR-tested `view/` component), [ADR-019](ADR-019-tanstack-cut-usesyncexternalstore-bridge.md) (the `useSyncExternalStore` bridge the hook reads through), [ADR-008](ADR-008-anti-slop-typed-primitives.md) (the border-only / no-saturated-fill render is anti-slop). Records the [phase-4 plan §1 R11 + the change-3c board rulings](../../v2-specs/_planning/phase-4-frontend-plan.md)

## Context
Design Spec §17.2 specifies the bead-dependency graph as a **symmetric** layout: layered left-to-right by
longest-path depth, with nodes **within a layer mirrored around a horizontal centerline**, bezier edges,
status-colored node borders, a legend, balance as fan-out grows, and a 90° rotation on mobile. R11 had
already isolated it as its own change because it is the hardest single component and its acceptance
apparatus — **golden-layout snapshots over pure positions** — differs from the Storybook visual-regression
the other primitives use. A 3-member board (architect · frontend/design-systems · Fowler) deliberated the
build-vs-buy, the module placement, the two-topic join-skew contract, and the 3c↔Phase-5 boundary before
any code was scaffolded; the ruling was near-unanimous.

The decisive observation: off-the-shelf layout libraries (dagre / elkjs / d3-dag / reactflow) solve a
*different* problem — within-layer **crossing-minimization** — which is ~80% of the library and is exactly
the step the §17.2 **centerline-mirror** ordering must **replace**. Buying means ripping out and overriding
the library's core while carrying its bundle + its nondeterminism (a golden-snapshot hazard we don't
control) — the **impedance-mismatch anti-pattern** (Fowler). The parts worth keeping (longest-path depth
ranking + bezier routing) are trivial.

## Decision
**Hand-roll the layout; buy nothing.** [`app/src/hooks/dag/layout.ts`](../../app/src/hooks/dag/layout.ts)
is a ~250-line dependency-free pure-TS module (the ANSI-parser sibling; zero React/DOM/runtime-deps):
`layout(nodes, edges, opts) → PositionedGraph`. It computes **longest-path depth ranking** (an iterative
DFS cycle guard breaks back-edges for ranking and flags them dashed for render — total over arbitrary
input, never hangs or NaNs); **centerline-mirror within-layer ordering** (a barycenter sort for readability,
**tie-broken by the stable `bead` id** for determinism, then symmetric slot offsets `i − (k−1)/2` around the
centerline — symmetry is structural, readability is the sort, orthogonal); token-spaced coordinates;
cubic-bezier edge `d` strings; and a `horizontal | vertical` **orientation** parameter (the 90° mobile
rotation is a single axis-swap, **not** a second algorithm). It is **deterministic** — all ordering derives
from the sorted id key, never Map/Set iteration or input-array order — so a given edge-set yields
byte-identical positions regardless of input order, and golden-layout snapshots are stable under input
permutation.

**Placement: a hooks-owned pure module, NOT `domain/`.** DAG layout is **presentation-derivation** (wire
structure → pixel coordinates), not orchestration-domain — *concern* is the test for domain-membership, not
purity (Fowler). No fifth `features/` layer; no layout compute in the component. The
[`useDependencyGraph(goal)`](../../app/src/hooks/use-dependency-graph.ts) hook joins the two query topics,
resolves status → border token, runs `layout`, and returns the props-ready VM + a stable `onSelectBead`
seam. The [`<DependencyGraph>`](../../app/src/view/components/DependencyGraph.tsx) is a **props-only** `view/`
SVG component: status color on the **border only** (anti-slop, never a saturated fill), neutral-seam bezier
edges, a real-DOM legend, and focusable/keyboard-activatable nodes — zero geometry.

**The two-topic join-skew contract (board F5).** `Dependencies` and `Beads` fold from two independent query
topics that can arrive out of step. The hook renders an edge **only when both endpoints resolve** to a known
goal bead; an unresolved endpoint renders as a **neutral placeholder node** (no status color) while its edge
is **held**; edges are goal-scoped. Never a silently-dropped edge, an `undefined` status, or a NaN
coordinate.

*If a future graph genuinely needs crossing-minimization at a scale hand-rolling can't serve, reconsider —
but 3c is bead-count scale (tens), symmetry-by-construction accepts crossings, and the YAGNI cuts (pan/zoom,
drag, edge-bundling, force-directed fallback, virtualization, minimap) are recorded as deliberate non-goals.*

## Realization
Landed in the **dependency-graph change** (Phase 4, change 3c): the pure `layout` module + its
golden-layout test suite (hand-verified exact positions/paths, determinism under permutation, palindromic-
`|slot|` symmetry, longest-path, the cycle guard, both orientations); the `useDependencyGraph` hook + a
gateway-driven join-skew suite; the props-only `<DependencyGraph>` with eight Storybook visual-regression
baselines + axe. No backend touched, the wire `protocol` consumed unchanged, **zero new runtime
dependencies**. The 90° rotation ships as a layout *parameter* (golden-tested both ways); its
**breakpoint→orientation wiring is change-4** (LayoutShell), the **node→router jump** (`onSelectBead`), the
**bento⇄graph toggle + bead-bento grid**, and the **dependency-aware bead picker** are **Phase-5** — all
homed in the durable [phase-4 plan ledger](../../v2-specs/_planning/phase-4-frontend-plan.md).

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
