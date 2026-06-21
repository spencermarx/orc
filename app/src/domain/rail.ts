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

/** The canonical ordered lifecycle phases (the 8-phase rail) — pinned once (DRY). */
export const LIFECYCLE_PHASES: readonly LifecyclePhase[] = [
  "Investigate",
  "Plan",
  "Decompose",
  "Dispatch",
  "Setup",
  "Build",
  "Review",
  "Deliver",
];

/** A phase's 1-based progress along the canonical rail (`done` of `total`) for the underline. */
export function phaseProgress(phase: LifecyclePhase): { total: number; done: number } {
  const idx = LIFECYCLE_PHASES.indexOf(phase);
  return { total: LIFECYCLE_PHASES.length, done: idx < 0 ? 0 : idx + 1 };
}
