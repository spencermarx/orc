// `LifecycleRail` — the goal phase rail, **data-driven** over `railNodeStates`
// (the domain derivation): it renders whatever ordered `RailNode[]` it is handed
// (done / active / pending), never a hard-coded phase count. Per the design
// reference: each node is an 18px bordered ring (not a filled dot) with its label
// *below*; `done` is a green-edged ring with a check, `active` adds the green
// ring-halo (a `ring-*`, not a glow shadow — keeps `no-glow`), `pending` is a quiet
// seam ring. Connector lines fill between nodes and go green once a segment is done.
// Props-only — the domain decided each node's state.

import { Check } from "lucide-react";

import type { LifecyclePhase } from "@orc/protocol";

import { cn } from "../cn";
import type { RailNode, RailNodeState } from "../../domain";
import { Text } from "./Text";

export type LifecycleRailProps = {
  nodes: readonly RailNode[];
  className?: string;
};

const NODE_RING: Record<RailNodeState, string> = {
  done: "border-phase-active text-phase-active",
  active: "border-phase-active text-phase-active ring-4 ring-phase-active/15",
  pending: "border-seam-strong text-ink-quaternary",
};

export function LifecycleRail({ nodes, className }: LifecycleRailProps) {
  const lastIndex = nodes.length - 1;
  return (
    <ol className={cn("flex items-center pb-5", className)} aria-label="lifecycle">
      {nodes.map((node, index) => {
        const isLast = index === lastIndex;
        return (
          <li key={node.phase} className={cn("flex items-center", !isLast && "flex-1")}>
            <span className="relative flex shrink-0 flex-col items-center">
              <span
                aria-current={node.state === "active" ? "step" : undefined}
                className={cn(
                  "grid size-[18px] place-items-center rounded-full border-[1.5px]",
                  NODE_RING[node.state],
                )}
              >
                {node.state === "done" ? (
                  <Check size={11} strokeWidth={2.4} aria-hidden />
                ) : node.state === "active" ? (
                  <span aria-hidden className="size-1.5 rounded-full bg-phase-active" />
                ) : null}
              </span>
              <Text
                variant="phase"
                treatment={node.state === "active" ? "ink" : undefined}
                className={cn(
                  "absolute top-[22px] whitespace-nowrap",
                  node.state === "active" && "font-semibold",
                )}
              >
                {phaseLabel(node.phase)}
              </Text>
            </span>
            {!isLast && (
              <span
                aria-hidden
                className={cn(
                  "mx-1.5 h-[1.5px] flex-1",
                  node.state === "done" ? "bg-phase-active" : "bg-seam-strong",
                )}
              />
            )}
          </li>
        );
      })}
    </ol>
  );
}

/** Phase labels render as-is (already display-cased). */
function phaseLabel(phase: LifecyclePhase): string {
  return phase;
}
