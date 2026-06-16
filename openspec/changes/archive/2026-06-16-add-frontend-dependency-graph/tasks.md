# Tasks — Dependency-graph DAG (Phase-4 change 3c)

The §17.2 symmetric DAG: a hand-rolled pure layout + a hook + a props-only SVG component. No new deps. Build
the slot-math FIRST (highest-rework-risk), golden-snapshot it, then the renderer.

## 1. The pure layout module (`hooks/dag/layout.ts`) — build + golden-test FIRST

- [x] 1.1 `layout(nodes, edges, opts: {orientation, spacing}) → PositionedGraph` — pure, zero React/DOM/deps.
- [x] 1.2 **Depth/rank:** Kahn topo-order; `depth = 0` for no-`depends_on`, else `1 + max(parent)`; multi-root
  + disconnected components; **cycle guard** (break back-edges for ranking, flag them for render).
- [x] 1.3 **Centerline-mirror within-layer ordering (PIN THIS FIRST):** barycenter sort tie-broken by `bead`
  id → symmetric slot offsets `i-(k-1)/2`. Hand-verify golden snapshots on 1/2/3/4-node layers + one lopsided
  fan-out **before** anything else.
- [x] 1.4 Coordinates (token spacing from `opts`); **cubic-bezier** edge `d` strings (horizontal control
  points); `orientation: vertical` axis-swap (rebuild beziers vertical) — one post-transform, not a 2nd algo.
- [x] 1.5 **Golden-layout snapshot tests** (`layout.test.ts`): empty/single/linear/fan-out/fan-in/diamond/
  multi-root/disconnected/cycle/join-skew → exact positions + paths; **determinism under input permutation**;
  the mirror-symmetry invariant (palindromic `|offset|`); longest-path correctness; both orientations. No
  `Math.random`/`Date`; ordering from the stable id key only.

## 2. The hook (`hooks/use-dependency-graph.ts`)

- [x] 2.1 `useDependencyGraph(goal)` — join `Dependencies{goal}` (`DependencyEdge[]`) + `Beads{goal}`
  (`BeadView{id,title,status}`) over the gateway; resolve status → border via `roleClasses ∘ statusToChip`;
  call `layout`; return the view-model + `onSelectBead(beadId)` (router wiring is Phase-5). Memoize on
  edge-set + orientation.
- [x] 2.2 **Join-skew contract (board F5):** render an edge only when **both** endpoints resolve; an unresolved
  endpoint → a **neutral placeholder node** (no status color) until `Beads` catches up. Never drop an edge
  silently / render `undefined` status / NaN a coordinate.
- [x] 2.3 Hook test (RTL/jsdom over a real fake-driven gateway): a `Dependencies` edge to a not-yet-loaded bead
  → placeholder node + held edge (the join-skew fixture); status resolves when `Beads` arrives.

## 3. The props-only SVG component (`view/components/DependencyGraph.tsx`)

- [x] 3.1 Props-only SVG: bezier `<path>` edges (neutral **seam** token; flagged back-edges dashed); nodes
  with **status border only** (`roleClasses`, no fill) + mono `id` (`<Text>`, ADR-018) + name + state; a
  **legend** mapping status colors. No layout compute, no raw color, no graph-layout import.
- [x] 3.2 a11y: focusable nodes + `aria-label` (id+name+state); `onSelectBead` keyboard-activatable; real-DOM
  legend.
- [x] 3.3 Storybook stories + visual-regression: empty/linear/fan-out/diamond/multi-root/disconnected/
  rotated-mobile + the status-border legend (one per `DomainStatus`).

## 4. Validate

- [x] 4.1 `openspec validate add-frontend-dependency-graph --strict`.
- [x] 4.2 `pnpm -r build` + `pnpm -r lint` (dep-cruiser: layout hooks-owned pure; component props-only `view/`;
  no new deps) green; `tsc --noEmit`; the **golden-layout** tests + the hook join-skew test + the **VR**
  snapshots + axe green; `pnpm e2e` walking-skeleton green; `no-v1-survivors` green. Then **archive** and report.

## Out of scope (homed)

- The **breakpoint→orientation wiring** + node→router jump → **change 4**. The **bento⇄graph toggle + bento
  grid** + the **dependency-aware bead picker** → **Phase 5**. pan/zoom, drag, edge-bundling, force-directed,
  virtualization, minimap, crossing-minimization → **NOT built** (bead-count scale; symmetry-by-construction).
