// The lifecycle-rail node-state derivation — data-driven over a goal's ordered
// phases, never a hard-coded count. Each node resolves to done/active/pending from
// its index relative to the current phase, so it works for any configured rail.

import type { LifecyclePhase } from "@orc/protocol";

export type RailNodeState = "done" | "active" | "pending";

export type RailNode = { phase: LifecyclePhase; state: RailNodeState };

export function railNodeStates(
  orderedPhases: readonly LifecyclePhase[],
  currentPhase: LifecyclePhase,
): RailNode[] {
  const current = orderedPhases.indexOf(currentPhase);
  return orderedPhases.map((phase, index) => ({
    phase,
    // `current === -1` (phase not on this rail) → every node is still pending.
    state: current === -1 ? "pending" : index < current ? "done" : index === current ? "active" : "pending",
  }));
}
