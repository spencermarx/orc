# Change: Add the dependency-graph DAG (Phase-4 change 3c)

## Why

Changes 1/2/3a/3b are done. 3c is the **dependency-graph DAG** (§17.2) — R11 isolated it as its own change
because it is the hardest single component and its acceptance apparatus (**golden-layout snapshots over pure
positions**) differs from the Storybook visual-regression the other primitives use. The design demands a
**symmetric** layout that off-the-shelf libraries do not produce: layered L-R by depth with **nodes within a
layer mirrored around a horizontal centerline**, bezier edges, status-colored node borders, a legend, balance
as fan-out grows, and a 90° mobile rotation. The scope below is board-resolved (hand-roll vs buy, the
module placement, the join-skew contract, the 3c↔Phase-5 boundary — see `design.md`).

## What Changes

One **new capability spec** (no backend touched; the wire `protocol` consumed unchanged; no migration):

- **ADD `frontend-dependency-graph`** — three artifacts mapping onto the deployed 4 layers (no fifth layer):
  - **A pure, hand-rolled layout module** (`hooks/`-owned, like the 3b ANSI parser; zero React/DOM/deps):
    `layout(nodes, edges, opts) → PositionedGraph`. **Longest-path depth ranking** (Kahn topo, cycle-guarded:
    break back-edges, render them flagged), **centerline-mirror within-layer ordering** (a barycenter sort with
    a **stable `bead`-id tie-break**, then symmetric slot offsets around the centerline — balanced as fan-out
    grows), token-spaced coordinates, **cubic-bezier** edge paths (horizontal control points, "fanning
    evenly"), and a **`orientation: horizontal | vertical`** parameter (the 90° mobile rotation = an axis swap;
    the breakpoint *wiring* is change-4). **Deterministic** (no `Math.random`/`Date`; ordering derives from the
    stable id key, never Map/Set iteration order) → golden-layout-snapshot-stable.
  - **A `useDependencyGraph(goal)` hook** — joins `Dependencies{goal}` (`DependencyEdge[]`) with `Beads{goal}`
    (`BeadView{id, title, status}`) via the gateway, resolves status → border token (`roleClasses` ∘
    `statusToChip`), calls the pure layout, returns the props-ready view-model + an `onSelectBead` jump
    callback (the router wiring is Phase-5).
  - **A props-only `view/` `<DependencyGraph>`** (SVG): renders positioned nodes (status color on the **border
    only** — anti-slop no-fill; id mono via `<Text>` + name + state), bezier `<path>` edges in the **neutral
    seam color** (flagged back-edges dashed), and the legend; a11y via focusable nodes + `aria-label`. Zero
    layout compute in the component.

## Impact

- **New capability spec:** `frontend-dependency-graph`. No deployed spec modified; no migration; the wire
  `protocol` consumed unchanged. **No new runtime dependencies** (hand-rolled; SVG via React).
- **`app/` changes:** `app/src/hooks/dag/layout.ts` (+ `layout.test.ts` golden snapshots), `app/src/hooks/
  use-dependency-graph.ts`, `app/src/view/components/DependencyGraph.tsx` (+ stories).
- **CI gates:** types → eslint/dep-cruiser (the layout module is hooks-owned pure-TS; the component is
  props-only `view/`) → **golden-layout snapshot tests** (positions/paths byte-stable; determinism under input
  permutation; the centerline-mirror symmetry invariant; longest-path correctness; the cycle guard; the
  join-skew placeholder) → **Storybook visual-regression** (the SVG: empty/linear/fan-out/diamond/multi-root/
  disconnected/rotated + the status-border legend) → axe.
- **The two-topic join-skew contract (board F5):** `Dependencies` and `Beads` are independent query topics
  that can arrive out of step. The hook SHALL render an edge only when both endpoints resolve, and render an
  unresolved endpoint as a **neutral placeholder node** (no status color) until `Beads` catches up — never
  drop an edge silently, never render `undefined` status, never NaN a coordinate.
- **The 3c ↔ later boundary:** 3c ships the DAG component + layout + hook, mountable + golden/VR-tested
  standalone. **Deferred:** the bento⇄graph **toggle** + the bento grid → **Phase-5 Goal screen**; the
  **breakpoint→orientation wiring** → **change-4 LayoutShell** (3c ships the rotation *capability*); the
  dependency-aware **bead picker** → **Phase-5** (R13 eviction; 3c emits `onSelectBead`, it does not build the
  picker); node→router jump wiring → Phase-5.
- **YAGNI (explicitly NOT built):** pan/zoom, drag-reposition, edge-bundling, force-directed fallback,
  large-graph virtualization, minimap, crossing-minimization (symmetry-by-construction accepts crossings).
  Bead-count scale (tens), not canvas-scale.
