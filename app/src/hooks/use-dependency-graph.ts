// `useDependencyGraph(goal)` — the §17.2 dependency-graph view-model. It joins the two
// query topics a DAG needs — `Dependencies{goal}` (`DependencyEdge[]`) + `Beads{goal}`
// (`BeadView[]`) — over the gateway snapshot, resolves each node's status → border token
// (`statusToChip` → a `Treatment`; the view applies `roleClasses`), runs the pure
// `hooks/dag/layout` to position everything, and returns the props-ready `DependencyGraph
// VM` + a stable `onSelectBead(beadId)` jump callback (the router wiring is Phase-5). The
// hook body only wires; the geometry lives in `layout`, the status maps in `domain/`.
//
// THE JOIN-SKEW CONTRACT (board F5): `Dependencies` and `Beads` fold from two independent
// topics that can arrive out of step. So: an edge renders only when **both** endpoints
// resolve to a known goal bead; an unresolved endpoint renders as a **neutral placeholder
// node** (no status color) until `Beads` catches up; the edge is **held** (not drawn)
// meanwhile. Never a silently-dropped edge, an `undefined` status, or a NaN coordinate.

import { useCallback, useMemo } from "react";

import type { BeadId, DomainStatus, GoalId } from "@orc/protocol";
import { beadsFrom, dependenciesFrom, statusToChip, type QueryResults, type Treatment } from "../domain";
import type { GatewaySnapshot } from "../gateway";
import type { DependencyGraphVM, DependencyNodeVM, LegendItemVM } from "../view";
import { layout, type DagEdge, type DagNode, type Orientation } from "./dag/layout";
import { useProjection } from "./use-projection";

/** A placeholder endpoint carries no status color — a neutral ink until `Beads` catches up. */
const PLACEHOLDER_TREATMENT: Treatment = "ink-quaternary";

export type UseDependencyGraphOptions = {
  /** The flow orientation — the 90° mobile rotation. The breakpoint wiring is change-4. */
  readonly orientation?: Orientation;
  /** The Phase-5 router jump, invoked when a node is selected (no-op until wired). */
  readonly onSelect?: (id: BeadId) => void;
};

export type UseDependencyGraph = {
  readonly graph: DependencyGraphVM;
  readonly onSelectBead: (id: BeadId) => void;
};

const selectQueryResults = (s: GatewaySnapshot): QueryResults => s.queryResults;

export function useDependencyGraph(
  goal: GoalId,
  options: UseDependencyGraphOptions = {},
): UseDependencyGraph {
  const { orientation = "horizontal", onSelect } = options;
  const queryResults = useProjection(selectQueryResults);

  const graph = useMemo(
    () => buildDependencyGraphVM(goal, queryResults, orientation),
    [goal, queryResults, orientation],
  );

  const onSelectBead = useCallback((id: BeadId) => onSelect?.(id), [onSelect]);

  return { graph, onSelectBead };
}

/**
 * Assemble the positioned VM from the snapshot — pure (no React). The join-skew contract
 * lives here: scope edges to the goal, hold edges with an unresolved endpoint, and emit
 * the unresolved endpoint as a neutral placeholder node.
 */
export function buildDependencyGraphVM(
  goal: GoalId,
  results: QueryResults,
  orientation: Orientation,
): DependencyGraphVM {
  const goalBeads = beadsFrom(results).filter((b) => b.goal === goal);
  const known = new Map(goalBeads.map((b) => [b.id, b]));
  const wireEdges = dependenciesFrom(results);

  const placeholders = new Set<BeadId>();
  const layoutEdges: DagEdge[] = [];
  for (const edge of wireEdges) {
    const beadKnown = known.has(edge.bead);
    const depKnown = known.has(edge.depends_on);
    // Scope to the goal: attribute an edge here only if at least one endpoint is one of
    // this goal's beads (a cross-goal edge has neither — skip it). An edge with neither
    // endpoint resolved is HELD (not attributable yet), never silently lost.
    if (!beadKnown && !depKnown) continue;
    if (beadKnown && depKnown) {
      // Both resolve → a live edge in flow direction (depends_on → bead).
      layoutEdges.push({ from: edge.depends_on, to: edge.bead });
    } else {
      // Exactly one endpoint resolved → the other becomes a placeholder; the edge is held.
      if (!beadKnown) placeholders.add(edge.bead);
      if (!depKnown) placeholders.add(edge.depends_on);
    }
  }

  const layoutNodes: DagNode[] = [
    ...goalBeads.map((b) => ({ id: b.id })),
    ...[...placeholders].map((id) => ({ id })),
  ];

  const positioned = layout(layoutNodes, layoutEdges, { orientation });

  const nodes: DependencyNodeVM[] = positioned.nodes.map((pn) => {
    const bead = known.get(pn.id as BeadId);
    if (bead === undefined) {
      return {
        id: pn.id as BeadId,
        x: pn.x,
        y: pn.y,
        idLabel: pn.id,
        name: "",
        state: "",
        borderTreatment: PLACEHOLDER_TREATMENT,
        placeholder: true,
        ariaLabel: `${pn.id} (loading)`,
      };
    }
    const chip = statusToChip(bead.status);
    return {
      id: bead.id,
      x: pn.x,
      y: pn.y,
      idLabel: bead.id,
      name: bead.title,
      state: chip.label,
      borderTreatment: chip.treatment,
      placeholder: false,
      ariaLabel: `${bead.id} ${bead.title} ${chip.label}`,
    };
  });

  const edges = positioned.edges.map((pe) => ({ id: `${pe.from}->${pe.to}`, d: pe.d, back: pe.back }));

  return {
    width: positioned.width,
    height: positioned.height,
    nodeW: positioned.nodeW,
    nodeH: positioned.nodeH,
    nodes,
    edges,
    legend: LEGEND,
    emptyLabel: "No beads yet",
  };
}

/** The status legend — one row per `DomainStatus`, the word + its border role token. */
const LEGEND: readonly LegendItemVM[] = (
  [
    ["Pending", { status: "Pending" }],
    ["Building", { status: "Building" }],
    ["Reviewing", { status: "Reviewing", round: 1 }],
    ["Question", { status: "Question" }],
    ["Blocked", { status: "Blocked" }],
    ["Resolving", { status: "Resolving" }],
    ["Paused", { status: "Paused" }],
    ["Done", { status: "Done" }],
  ] as ReadonlyArray<readonly [string, DomainStatus]>
).map(([label, status]) => ({ label, treatment: statusToChip(status).treatment }));
