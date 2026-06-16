## Context

Phase-4 change 3c: the dependency-graph DAG (§17.2) — R11's hardest, t-spec'd component. Consumes
`Dependencies{goal}` (`DependencyEdge {bead, depends_on}`) + `Beads{goal}` (`BeadView{id, title, status}`).
`roleClasses`/`statusToChip` give status→border token; `view/` is props-only; the 3b ANSI parser
(`hooks/ansi/parser.ts`) is the hooks-owned-pure-module precedent. A 3-member board (architect ·
frontend/design-systems · Fowler) deliberated; near-unanimous.

## Decisions (board-resolved)

- **F1 — HAND-ROLL the layout; buy nothing (unanimous).** dagre/elkjs/d3-dag/reactflow solve a *different*
  problem — within-layer **crossing-minimization** — which is the ~80% of the lib, and is exactly the step
  §17.2's **centerline-mirror** ordering must replace. Buying means ripping out and overriding the lib's core
  while carrying its bundle + nondeterminism (a golden-snapshot hazard we don't control) — the
  **impedance-mismatch anti-pattern** (Fowler). The parts we keep (longest-path depth ranking + bezier
  routing) are trivial. A ~150-line dependency-free pure module is the right call, matching the repo's
  hand-rolled-ANSI-parser precedent. The pure function is trivially golden-snapshot-stable.
- **The layout algorithm.** (1) **Depth/rank:** Kahn topo-order; `depth(n) = 0` if no `depends_on` else
  `1 + max(depth(parents))`. Multi-root + disconnected components fall out (each component has a depth-0 root,
  sharing the depth columns). **Cycle guard:** the topo pass detects residual cycles; break by ignoring the
  back-edge for ranking, keep it for rendering as a **flagged** (dashed) edge — total over arbitrary input
  (required for determinism). (2) **Within-layer centerline-mirror ordering:** sort each layer by **barycenter**
  of placed parents (the readability lever — pulls a node toward its upstream), **tie-broken by `bead` id**
  (the determinism guarantee — identical edge-sets → byte-identical layout regardless of input array order);
  then map the sorted sequence to **symmetric slot offsets** `i - (k-1)/2` around the centerline (1→{0},
  2→{±.5}, 3→{−1,0,+1} …). Symmetry is structural (the offset formula); readability is the sort; orthogonal,
  so we get both. (3) **Coordinates:** `x = depth·(NODE_W+LAYER_GAP)`, `y = centerY + slot·(NODE_H+ROW_GAP)`;
  spacing from `opts` (token-derived; fixed in golden tests). (4) **Bezier edges:** cubic, control points
  offset horizontally along the layer gap (`C1=(P0.x+dx·K, P0.y)`, `C2=(P3.x−dx·K, P3.y)`) → horizontal
  tangents = even fan; emit the path `d` string so the component does zero geometry. (5) **Rotation:**
  `orientation: vertical` swaps x↔y (and rebuilds beziers vertical) — one flag, one post-transform, the mirror
  preserved; **NOT** a second algorithm.
- **F2 — Placement: hooks-owned pure module, NOT domain (board).** `hooks/dag/layout.ts` (pure, +
  `layout.test.ts`) — the ANSI-parser sibling. `hooks/use-dependency-graph.ts` (the hook). `view/components/
  DependencyGraph.tsx` (props-only). **It is NOT `domain/`:** domain models the *orchestration* domain;
  DAG layout is **presentation-derivation** (wire data → pixel coordinates). Purity is not the test for
  domain-membership — *concern* is (Fowler). No fifth `features/` layer; no compute-in-component.
- **F3 — Render: SVG (unanimous).** Bezier edges are native SVG `<path>`; token-colored borders apply
  `roleClasses` directly; a11y via focusable nodes + `role`/`aria-label` + a real-DOM legend; deterministic
  geometry → VR-stable; bead-count scale → SVG is comfortably in budget and crisp. Nodes may use
  `<foreignObject>` for label layout (`<Text mono>` id + name + state); edges always `<path>`. **Status color
  on the BORDER only** (anti-slop no-saturated-fill); edges in the **neutral seam** token.
- **F5 — The two-topic join-skew contract (architect; the brief's omission).** `Dependencies` and `Beads`
  fold from two independent query topics that can update out of step. The hook SHALL: render an edge only when
  **both** endpoints resolve to a known bead; render an unresolved endpoint as a **neutral placeholder/skeleton
  node** (`border-ink-quaternary`, no status color) until `Beads` catches up. Never drop an edge silently,
  never render `undefined` status, never NaN a coordinate. A hook-level join-skew t-spec fixture proves it.
- **The 3c ↔ Phase-5/change-4 boundary.** 3c = the standalone DAG component + layout + hook. The **90° rotation
  is a layout parameter** (golden-tested in both orientations); the **breakpoint→orientation wiring is
  change-4** (LayoutShell). The bento⇄graph **toggle** + the bento grid = **Phase-5 Goal screen**. The
  dependency-aware **bead picker** stays **Phase-5-evicted** (R13); 3c emits an `onSelectBead(beadId)` callback
  prop (in scope) but does NOT build the picker dropdown or the router wiring (Phase-5).

## Determinism & the highest-rework-risk decision

- **Determinism (R11):** no `Math.random`/`Date`/`performance.now`; the layer + within-layer ordering derive
  from a **total stable key** (`bead` id), never Map/Set iteration or input-array order; the mirror slot
  assignment is a pure function of (layer size, sorted index). → golden snapshots are byte-stable, incl. under
  input permutation.
- **Highest-rework-risk (Fowler): the centerline-mirror slot-assignment math** (odd/even layer counts, the
  centerline node, unbalanced fan-out, rotation invariance). **Pin it FIRST** with hand-verified golden
  snapshots on small cases (1/2/3/4-node layers + one lopsided fan-out) **before** the SVG renderer — the
  renderer is low-risk; the slot math is load-bearing.

## YAGNI cuts (NOT built)

pan/zoom, drag-reposition, edge-bundling, force-directed fallback, large-graph virtualization, minimap,
crossing-minimization (symmetry-by-construction accepts crossings), the bead picker (Phase-5). Bead-count
scale (tens), not canvas-scale; full recompute on `Dependencies` change (memoized on edge-set+orientation).

## Tests

- **Golden-layout (the pure function — the high-value gate):** table-driven fixtures (empty, single, linear
  chain, fan-out, fan-in, diamond, multi-root, disconnected, **cycle**, **join-skew**) → exact `{x,y}` per node
  + exact bezier `d` strings; determinism asserted by **input permutation → identical output**; the
  mirror-symmetry invariant (per-layer `|slotOffset|` multiset is palindromic); both orientations.
- **Component VR (Storybook):** the same fixtures fed *positioned* data — empty/linear/fan-out/diamond/
  multi-root/disconnected/rotated + the status-border legend across all `DomainStatus`. Deterministic positions
  → no flake.
- **a11y:** nodes focusable with `aria-label` (id+name+state); legend readable; `onSelectBead`
  keyboard-activatable. **Perf bound:** layout O(V+E), render O(V+E) DOM; acceptance = tens of beads (explicitly
  NOT thousands).

## Deferred (homed)

Change 4: the breakpoint→orientation wiring + node→router jump. Phase 5: the bento⇄graph toggle + bento grid +
the bead picker. (No new backend gap — `Dependencies`/`Beads` are deployed; the DAG needs nothing from
BF-1/2/3/4.)
