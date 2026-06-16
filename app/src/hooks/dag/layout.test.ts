// Golden-layout tests — pure, zero React/I/O. The high-value gate: the layout is a
// pure function of (nodes, edges, orientation), so exact `{x,y}` per node + exact bezier
// `d` strings are byte-stable and hand-verifiable. We pin the highest-rework-risk piece
// FIRST — the centerline-mirror slot math — on 1/2/3/4-node layers + a lopsided fan-out,
// then assert the structural invariants (determinism under input permutation, palindromic
// `|slot|`, longest-path depth, the cycle guard, both orientations) over the harder shapes.
//
// Positions use `DEFAULT_SPACING` (nodeW 168 / nodeH 72 / layerGap 96 / rowGap 28 / pad
// 24): horizontal depthPitch = 168+96 = 264, crossPitch = 72+28 = 100; a node's top-left
// = center − (84, 36).

import { describe, expect, it } from "vitest";

import { DEFAULT_SPACING, layout, type DagEdge, type DagNode, type PositionedGraph } from "./layout";

/** Build node objects from ids. */
const ns = (...ids: string[]): DagNode[] => ids.map((id) => ({ id }));
/** Build a flow edge `from → to` (prerequisite → dependent). */
const e = (from: string, to: string): DagEdge => ({ from, to });

/** A placed node's resolved coordinates + structure, keyed for terse assertions. */
function at(g: PositionedGraph, id: string): { x: number; y: number; depth: number; slot: number } {
  const n = g.nodes.find((m) => m.id === id);
  if (n === undefined) throw new Error(`no node ${id}`);
  return { x: n.x, y: n.y, depth: n.depth, slot: n.slot };
}

/** The bezier `d` for an edge. */
function path(g: PositionedGraph, from: string, to: string): string {
  const edge = g.edges.find((m) => m.from === from && m.to === to);
  if (edge === undefined) throw new Error(`no edge ${from}->${to}`);
  return edge.d;
}

describe("layout — the empty / degenerate cases never NaN", () => {
  it("an empty graph yields an empty, finite canvas", () => {
    const g = layout([], []);
    expect(g.nodes).toEqual([]);
    expect(g.edges).toEqual([]);
    expect(g.width).toBe(DEFAULT_SPACING.pad * 2);
    expect(g.height).toBe(DEFAULT_SPACING.pad * 2);
  });

  it("a single node sits at the padded top-left of its centerline", () => {
    const g = layout(ns("a"), []);
    expect(at(g, "a")).toEqual({ x: 24, y: 24, depth: 0, slot: 0 });
    expect(g.width).toBe(216); // 48 + 168
    expect(g.height).toBe(120); // 48 + 72
  });
});

describe("layout — longest-path depth ranking", () => {
  it("a linear chain places each node one layer deeper", () => {
    const g = layout(ns("a", "b", "c"), [e("a", "b"), e("b", "c")]);
    expect(at(g, "a").depth).toBe(0);
    expect(at(g, "b").depth).toBe(1);
    expect(at(g, "c").depth).toBe(2);
    expect(at(g, "b").x).toBe(288); // 24 + 264
    expect(at(g, "c").x).toBe(552); // 24 + 2·264
  });

  it("a diamond ranks the sink by its LONGEST path, not its shortest", () => {
    // a→b, a→c, b→d, c→d : d is reachable in 2 hops via either arm — depth 2, never 1.
    const g = layout(ns("a", "b", "c", "d"), [e("a", "b"), e("a", "c"), e("b", "d"), e("c", "d")]);
    expect(at(g, "d").depth).toBe(2);
    expect(at(g, "d")).toEqual({ x: 552, y: 74, depth: 2, slot: 0 });
    // The two middle nodes mirror around the centerline (slots ∓½).
    expect(at(g, "b").slot).toBe(-0.5);
    expect(at(g, "c").slot).toBe(0.5);
  });

  it("multi-root + disconnected components share the depth columns", () => {
    // Two independent chains: a→b and x→y. Both roots are depth 0, both sinks depth 1.
    const g = layout(ns("a", "b", "x", "y"), [e("a", "b"), e("x", "y")]);
    expect(at(g, "a").depth).toBe(0);
    expect(at(g, "x").depth).toBe(0);
    expect(at(g, "b").depth).toBe(1);
    expect(at(g, "y").depth).toBe(1);
  });
});

describe("layout — centerline-mirror slot assignment (the pinned-first math)", () => {
  // The slot offsets `i - (k-1)/2` for k = 1..4, asserted directly off a single fan-out.
  it("k=1 yields slots {0}", () => {
    expect(slotsForFanOut(1)).toEqual([0]);
  });
  it("k=2 yields slots {-0.5, +0.5}", () => {
    expect(slotsForFanOut(2)).toEqual([-0.5, 0.5]);
  });
  it("k=3 yields slots {-1, 0, +1}", () => {
    expect(slotsForFanOut(3)).toEqual([-1, 0, 1]);
  });
  it("k=4 yields slots {-1.5, -0.5, +0.5, +1.5}", () => {
    expect(slotsForFanOut(4)).toEqual([-1.5, -0.5, 0.5, 1.5]);
  });

  it("the 3-fan-out resolves to exact, hand-verified coordinates", () => {
    const g = layout(ns("a", "b", "c", "d"), [e("a", "b"), e("a", "c"), e("a", "d")]);
    // crossCenter = 24 + 36 + 1·100 = 160; layer-1 slots −1/0/+1 ⇒ cy 60/160/260.
    expect(at(g, "a")).toEqual({ x: 24, y: 124, depth: 0, slot: 0 });
    expect(at(g, "b")).toEqual({ x: 288, y: 24, depth: 1, slot: -1 });
    expect(at(g, "c")).toEqual({ x: 288, y: 124, depth: 1, slot: 0 });
    expect(at(g, "d")).toEqual({ x: 288, y: 224, depth: 1, slot: 1 });
    expect(g.height).toBe(320); // 48 + 72 + 2·100
  });

  it("every layer's |slot| multiset is palindromic (structural symmetry)", () => {
    // A lopsided shape: a fans to 5, one of which fans again — still symmetric per layer.
    const g = layout(
      ns("r", "a", "b", "c", "d", "e", "f", "g"),
      [e("r", "a"), e("r", "b"), e("r", "c"), e("r", "d"), e("r", "e"), e("a", "f"), e("a", "g")],
    );
    for (const depth of [0, 1, 2]) {
      const slots = g.nodes
        .filter((n) => n.depth === depth)
        .map((n) => n.slot)
        .sort((a, b) => a - b);
      // Symmetric about 0: negating + reversing the sorted slots reproduces them
      // (every +s has a −s partner; 0 appears iff the layer size is odd).
      expect(slots).toEqual(slots.map((s) => -s + 0).reverse()); // +0 normalizes −0
    }
  });
});

describe("layout — barycenter readability (sort) is orthogonal to mirror (symmetry)", () => {
  it("a child sorts toward the slot of its upstream parent", () => {
    // Two parents p0 (slot −½) and p1 (slot +½); p0 has one child, p1 has two.
    // The children layer is ordered by parent barycenter, so p0's child sits leftmost.
    const g = layout(
      ns("p0", "p1", "c0", "c1", "c2"),
      [e("root", "p0"), e("root", "p1"), e("p0", "c0"), e("p1", "c1"), e("p1", "c2")],
    );
    const childSlots = g.nodes
      .filter((n) => n.depth === 2)
      .sort((m, n) => m.slot - n.slot)
      .map((n) => n.id);
    // c0 (under the left parent) is left of c1/c2 (under the right parent).
    expect(childSlots[0]).toBe("c0");
  });
});

describe("layout — determinism (R11): byte-stable under input permutation", () => {
  it("a shuffled permutation of the same edges/nodes yields identical output", () => {
    const nodes = ns("a", "b", "c", "d", "e");
    const edges = [e("a", "b"), e("a", "c"), e("b", "d"), e("c", "d"), e("d", "e")];
    const forward = layout(nodes, edges);
    // Reverse BOTH lists (a non-trivial permutation) — ordering must derive from the id
    // key, never the array order.
    const shuffled = layout([...nodes].reverse(), [...edges].reverse());
    expect(shuffled).toEqual(forward);
  });

  it("is stable across repeated runs (no Math.random/Date)", () => {
    const nodes = ns("x", "y", "z");
    const edges = [e("x", "y"), e("x", "z")];
    expect(layout(nodes, edges)).toEqual(layout(nodes, edges));
  });
});

describe("layout — the cycle guard: a malformed payload never hangs or NaNs", () => {
  it("breaks a back-edge for ranking, flags it for render, stays finite", () => {
    // a→b→c→a is a 3-cycle. The DFS back-edge (c→a) is broken for depth, flagged dashed.
    const g = layout(ns("a", "b", "c"), [e("a", "b"), e("b", "c"), e("c", "a")]);
    for (const n of g.nodes) {
      expect(Number.isFinite(n.x)).toBe(true);
      expect(Number.isFinite(n.y)).toBe(true);
      expect(Number.isFinite(n.depth)).toBe(true);
    }
    const flagged = g.edges.filter((edge) => edge.back);
    expect(flagged).toHaveLength(1);
    expect(flagged[0]).toMatchObject({ from: "c", to: "a" });
    // The two forward edges are not flagged.
    expect(g.edges.filter((edge) => !edge.back).map((edge) => `${edge.from}${edge.to}`).sort()).toEqual(["ab", "bc"]);
    // No bezier `d` contains NaN.
    for (const edge of g.edges) expect(edge.d).not.toMatch(/NaN/);
  });

  it("a self-loop is treated as a flagged back-edge without hanging", () => {
    const g = layout(ns("a"), [e("a", "a")]);
    expect(at(g, "a").depth).toBe(0);
    expect(g.edges[0]?.back).toBe(true);
  });
});

describe("layout — join-skew robustness (the layout half): a dangling endpoint is placed", () => {
  it("an edge to an id absent from `nodes` still yields a finite, positioned node", () => {
    // The hook adds a placeholder for `ghost`; layout must not drop or NaN it.
    const g = layout(ns("a"), [e("a", "ghost")]);
    expect(g.nodes.map((n) => n.id).sort()).toEqual(["a", "ghost"]);
    expect(Number.isFinite(at(g, "ghost").x)).toBe(true);
    expect(at(g, "ghost").depth).toBe(1);
  });
});

describe("layout — bezier edge paths (exact, hand-verified)", () => {
  it("a linear edge fans horizontally with control points at the gap midpoint", () => {
    const g = layout(ns("a", "b"), [e("a", "b")]);
    // p0 = (192, 60), p3 = (288, 60), mx = 240; horizontal tangents at both ends.
    expect(path(g, "a", "b")).toBe("M 192 60 C 240 60 240 60 288 60");
  });

  it("a fan-out edge bends from the shared source to the offset target", () => {
    const g = layout(ns("a", "b", "c", "d"), [e("a", "b"), e("a", "c"), e("a", "d")]);
    // a center (108,160) → b center (372,60): p0=(192,160), p3=(288,60), mx=240.
    expect(path(g, "a", "b")).toBe("M 192 160 C 240 160 240 60 288 60");
  });
});

describe("layout — the vertical orientation is an axis swap, not a second algorithm", () => {
  it("transposes coordinates while preserving the mirror symmetry", () => {
    const edges = [e("a", "b"), e("a", "c"), e("a", "d")];
    const h = layout(ns("a", "b", "c", "d"), edges, { orientation: "horizontal" });
    const v = layout(ns("a", "b", "c", "d"), edges, { orientation: "vertical" });
    // Depth + slot (the structure) are orientation-invariant.
    for (const id of ["a", "b", "c", "d"]) {
      expect(at(v, id).depth).toBe(at(h, id).depth);
      expect(at(v, id).slot).toBe(at(h, id).slot);
    }
    // The flow is rotated 90°: depth runs DOWN (y), the fan spreads ACROSS (x). The
    // node card keeps its 168×72 size, so the canvas is the rotated *flow*, not a naive
    // w↔h transpose. Vertical: depthPitch = 72+96 = 168, crossPitch = 168+28 = 196.
    expect(v.width).toBe(608); // 48 + 168 + 2·196 (the fan across)
    expect(v.height).toBe(288); // 48 + 72 + 1·168 (two depth bands)
    expect(at(v, "a").depth).toBe(0);
    expect(at(v, "b").y).toBe(at(v, "c").y); // same depth ⇒ same vertical band
    expect(at(v, "b").y).toBeGreaterThan(at(v, "a").y); // depth 1 is below the root
  });

  it("emits vertical-tangent beziers in the vertical orientation", () => {
    const g = layout(ns("a", "b"), [e("a", "b")], { orientation: "vertical" });
    // Single chain: a (cx centered) top at pad; the bezier runs top→bottom with the
    // control points sharing the source/target x and meeting at the gap midpoint y.
    const edge = g.edges[0];
    expect(edge?.d).toMatch(/^M \S+ \S+ C/);
    expect(edge?.d).not.toMatch(/NaN/);
  });
});

/** Layout a single root fanning to `k` children; return the children's slots, sorted. */
function slotsForFanOut(k: number): number[] {
  const kids = Array.from({ length: k }, (_, i) => `c${i}`);
  const g = layout(ns("root", ...kids), kids.map((c) => e("root", c)));
  return g.nodes
    .filter((n) => n.depth === 1)
    .map((n) => n.slot)
    .sort((a, b) => a - b);
}
