// `DependencyGraph` — the §17.2 bead-dependency DAG, **props-only** (the `useDependency
// Graph` hook joins the two query topics, resolves status → border token, and runs the
// pure `hooks/dag/layout` to produce this fully-positioned view-model). The component
// does **zero** layout math and holds **no** graph-layout import: it draws the positioned
// model as SVG.
//
// ANTI-SLOP (Design Spec §17.2): status color rides the node **border only** — never a
// saturated fill; edges are the **neutral seam** token (a cycle back-edge is dashed).
// Nodes are real-DOM `<foreignObject>` cards so `roleClasses(...).border`, `<Text>` (the
// mono id + name + state, ADR-018), focus, and keyboard activation all work natively; the
// legend is real DOM. A placeholder node (an endpoint whose `Beads` row hasn't folded yet)
// carries no status color — the join-skew contract, resolved in the hook.

import type { BeadId } from "@orc/protocol";

import type { Treatment } from "../../domain";
import { cn } from "../cn";
import { roleClasses } from "../roles";
import { Text } from "./Text";

/** A positioned graph node — `{x,y}` from the pure layout, display fields from the join. */
export type DependencyNodeVM = {
  readonly id: BeadId;
  /** Top-left corner (layout-derived; the component never computes geometry). */
  readonly x: number;
  readonly y: number;
  /** The mono bead id (the card's machine identity). */
  readonly idLabel: string;
  /** The bead title (empty for a placeholder). */
  readonly name: string;
  /** The round-bearing status word (empty for a placeholder). */
  readonly state: string;
  /** The border role token (status color; a neutral ink for a placeholder). */
  readonly borderTreatment: Treatment;
  /** A neutral placeholder — its `Beads` row hasn't folded yet (join-skew). */
  readonly placeholder: boolean;
  /** The focusable node's accessible name (id + name + state). */
  readonly ariaLabel: string;
};

/** A positioned edge — the bezier `d` + the cycle `back` flag (rendered dashed). */
export type DependencyEdgeVM = {
  readonly id: string;
  readonly d: string;
  readonly back: boolean;
};

/** A legend row — a status word + its border role token. */
export type LegendItemVM = {
  readonly label: string;
  readonly treatment: Treatment;
};

/** The fully-resolved dependency-graph view-model (every position + treatment pre-mapped). */
export type DependencyGraphVM = {
  readonly width: number;
  readonly height: number;
  readonly nodeW: number;
  readonly nodeH: number;
  readonly nodes: readonly DependencyNodeVM[];
  readonly edges: readonly DependencyEdgeVM[];
  readonly legend: readonly LegendItemVM[];
  /** Shown when the goal has no beads to graph. */
  readonly emptyLabel: string;
};

export type DependencyGraphProps = DependencyGraphVM & {
  /** The Phase-5 router jump — a node activates it on click / Enter / Space. */
  readonly onSelectBead?: (id: BeadId) => void;
  readonly className?: string;
};

export function DependencyGraph({
  width,
  height,
  nodeW,
  nodeH,
  nodes,
  edges,
  legend,
  emptyLabel,
  onSelectBead,
  className,
}: DependencyGraphProps) {
  return (
    <figure className={cn("flex flex-col gap-3", className)}>
      {nodes.length === 0 ? (
        <Text variant="meta" as="p">
          {emptyLabel}
        </Text>
      ) : (
        <svg
          viewBox={`0 0 ${width} ${height}`}
          width={width}
          height={height}
          role="group"
          aria-label="Dependency graph"
          className="max-w-full"
        >
          <g>
            {edges.map((edge) => (
              <path
                key={edge.id}
                d={edge.d}
                fill="none"
                strokeWidth={1.5}
                strokeDasharray={edge.back ? "5 4" : undefined}
                className="stroke-seam"
              />
            ))}
          </g>
          {nodes.map((node) => (
            <foreignObject key={node.id} x={node.x} y={node.y} width={nodeW} height={nodeH}>
              <DependencyNode node={node} onSelectBead={onSelectBead} />
            </foreignObject>
          ))}
        </svg>
      )}

      <ul className="flex flex-wrap gap-x-4 gap-y-1" aria-label="Status legend">
        {legend.map((item) => (
          <li key={item.label} className="flex items-center gap-1.5">
            <span
              aria-hidden="true"
              className={cn("inline-block size-3 rounded-full border-2 bg-surface-raised", roleClasses(item.treatment).border)}
            />
            <Text variant="meta">{item.label}</Text>
          </li>
        ))}
      </ul>
    </figure>
  );
}

/** One DAG node card. Interactive when resolved (a focusable `<button>`); inert when a placeholder. */
function DependencyNode({
  node,
  onSelectBead,
}: {
  node: DependencyNodeVM;
  onSelectBead?: (id: BeadId) => void;
}) {
  const body = (
    <>
      <Text variant="term" truncate className="text-ink">
        {node.idLabel}
      </Text>
      {node.name !== "" && (
        <Text variant="body" truncate>
          {node.name}
        </Text>
      )}
      {node.state !== "" && <Text variant="meta">{node.state}</Text>}
    </>
  );

  // The status color rides the BORDER only (anti-slop no-fill); a placeholder is a
  // neutral, dashed, non-interactive skeleton until `Beads` catches up.
  const frame = cn(
    "flex h-full w-full flex-col justify-center gap-0.5 overflow-hidden rounded-md border-2 bg-surface-raised px-3 text-left",
    roleClasses(node.borderTreatment).border,
    node.placeholder && "border-dashed",
  );

  if (node.placeholder) {
    return (
      <div className={frame} aria-label={node.ariaLabel}>
        {body}
      </div>
    );
  }

  return (
    <button
      type="button"
      className={cn(frame, "outline-none transition-colors hover:bg-surface-control focus-visible:ring-2 focus-visible:ring-ring-focus")}
      aria-label={node.ariaLabel}
      onClick={() => onSelectBead?.(node.id)}
    >
      {body}
    </button>
  );
}
