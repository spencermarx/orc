# frontend-dependency-graph Specification

## Purpose
TBD - created by archiving change add-frontend-dependency-graph. Update Purpose after archive.
## Requirements
### Requirement: A hand-rolled, deterministic, pure DAG layout module
The dependency-graph layout SHALL be a **hand-rolled pure-TS module** (hooks-layer-owned, like the 3b ANSI
parser — zero React/DOM/runtime-deps), NOT a graph-layout library: dagre/elkjs/d3-dag minimize edge crossings,
which is precisely the within-layer ordering the §17.2 **centerline-mirror** symmetry must replace, so a
library would be overridden at its core (the impedance-mismatch anti-pattern). `layout(nodes, edges, opts:
{orientation}) → PositionedGraph` SHALL compute: **longest-path depth ranking** (Kahn topological order;
`depth = 0` for beads with no `depends_on`, else `1 + max(parent depth)`; multi-root + disconnected components
supported; a **cycle guard** that breaks back-edges for ranking and renders them flagged); **centerline-mirror
within-layer ordering** (a barycenter sort tie-broken by `bead` id, then symmetric slot offsets around the
horizontal centerline — balanced as fan-out grows); token-spaced coordinates; **cubic-bezier** edge paths
(horizontal control points); and a **`orientation: horizontal | vertical`** parameter (the mobile 90° rotation
= an axis swap, not a second algorithm). It SHALL be **deterministic**: no `Math.random`/`Date`; all ordering
derives from a **total stable key** (`bead` id), never Map/Set iteration or input-array order — so a given
edge-set yields byte-identical positions regardless of input order.

#### Scenario: The layout is deterministic and golden-stable under input permutation
- **WHEN** `layout` runs on an edge-set, then again on a shuffled permutation of the same edges/nodes
- **THEN** both produce byte-identical positions + bezier paths (the stable id key, not array order, drives
  ordering) — and the golden-layout snapshot for that fixture is stable across runs

#### Scenario: Within each layer, nodes mirror symmetrically around the centerline
- **WHEN** a layer holds k nodes
- **THEN** their slot offsets are symmetric about the centerline (the multiset of `|offset|` is palindromic;
  1→{0}, 2→{±½}, 3→{−1,0,+1} …), and a 90° `vertical` orientation transposes the axes preserving the symmetry

#### Scenario: A cycle or malformed payload never hangs or NaNs
- **WHEN** the edge-set contains a back-edge / cycle
- **THEN** the layout breaks the back-edge for ranking (rendering it flagged), produces a finite NaN-free
  layout, and never hangs

### Requirement: The hook joins the two query topics safely (join-skew contract)
`useDependencyGraph(goal)` SHALL join `Dependencies{goal}` (`DependencyEdge[]`) with `Beads{goal}`
(`BeadView{id, title, status}`) over the gateway, resolve each node's status → border token (`roleClasses` ∘
`statusToChip`), call the pure `layout`, and return the props-ready view-model + an `onSelectBead(beadId)`
jump callback (the router wiring is Phase-5). Because the two topics fold independently and can arrive out of
step, it SHALL render an edge **only when both endpoints resolve** to a known bead, and render an **unresolved
endpoint as a neutral placeholder node** (no status color) until `Beads` catches up — it SHALL NOT drop an edge
silently, render `undefined` status, or NaN a coordinate.

#### Scenario: An edge to a not-yet-loaded bead degrades to a placeholder, never a crash
- **WHEN** `Dependencies` references a `BeadId` not yet present in the folded `Beads`
- **THEN** the endpoint renders as a neutral placeholder node (until `Beads` catches up) and the edge is held
  until both endpoints resolve — no silent drop, no `undefined` status, no NaN coordinate

### Requirement: A props-only SVG DependencyGraph view component
`<DependencyGraph>` SHALL be a **props-only** `view/` component (no queries, no layout compute) rendering the
positioned view-model as **SVG**: bezier `<path>` edges in the **neutral seam** token (flagged back-edges
dashed), nodes whose **border** carries the status color (`roleClasses` — status on the border ONLY, never a
saturated fill) and whose body shows the mono `id` (`<Text>`/JetBrains Mono, ADR-018) + name + state, and a
**legend** mapping status colors. Nodes SHALL be focusable with an `aria-label` (id + name + state) and
`onSelectBead` keyboard-activatable; the legend is real DOM. The component SHALL NOT contain layout math or a
graph-layout dependency.

#### Scenario: Status renders on the border via tokens; the component holds no layout logic
- **WHEN** `<DependencyGraph>` is given a positioned view-model
- **THEN** it renders the SVG nodes (status-colored border via `roleClasses`, no fill), the neutral-seam bezier
  edges, and the legend — with no layout computation, no raw color string, and no graph-layout import in the
  component

### Requirement: The DAG ships standalone; the surfaces and the breakpoint wiring are deferred
The change SHALL deliver the DAG as a standalone, mountable, golden-layout- and visual-regression-tested
component. The **90° rotation is a layout parameter** (`orientation`, golden-tested in both); the
**breakpoint→orientation wiring** is change-4 (LayoutShell), the **bento⇄graph toggle + the bead-bento grid**
are the Phase-5 Goal screen, and the **dependency-aware bead picker** stays Phase-5-evicted (the component
emits `onSelectBead`; it does not build the picker or the router jump). The change SHALL NOT build pan/zoom,
drag, edge-bundling, force-directed fallback, virtualization, a minimap, or crossing-minimization (bead-count
scale; symmetry-by-construction).

#### Scenario: The rotation capability ships; the breakpoint trigger does not
- **WHEN** the layout is called with `orientation: vertical`
- **THEN** it produces the rotated symmetric layout (golden-tested), but no breakpoint/media-query calls it
  yet — that wiring is change-4

