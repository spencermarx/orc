// The `caused_by` → War-Log projection. The War Log is a projection of folded
// **Fleet** events carrying their `caused_by` as **provenance** (grouping a
// command's imperative-shell fan-out) — NOT a read-your-writes contract
// (read-your-writes is the synchronous `CommandResult`). Each entry extracts its
// subject `EntityRef` per `EventKind` arm via a total, `never`-defaulted function.

import type { CorrelationId, EntityRef, EventKind, ProjectId, Seq } from "@orc/protocol";

export type WarLogEntry = {
  seq: Seq;
  project: ProjectId;
  event: EventKind;
  /** The entity the event is about — per-`EventKind` extraction, `null` for run/daemon events. */
  entity: EntityRef | null;
  /** The command-cascade provenance correlation; `null` for autonomous/liveness/output events. */
  causedBy: CorrelationId | null;
};

export type WarLogProjection = {
  /** A bounded ring of the most recent entries (oldest dropped first). */
  entries: readonly WarLogEntry[];
  /** Grouping by provenance correlation — a command's fan-out read in one place. */
  byCorrelation: ReadonlyMap<CorrelationId, readonly WarLogEntry[]>;
};

export const EMPTY_WAR_LOG: WarLogProjection = { entries: [], byCorrelation: new Map() };

/** The subject entity of an event — total over the `EventKind` union (`never`-defaulted). */
export function entityForEvent(event: EventKind): EntityRef | null {
  switch (event.event) {
    // Run / daemon events carry a `RunId` or nothing — not an entity node.
    case "DaemonReady":
    case "AgentSpawned":
    case "AgentOutput":
    case "AgentRunStateChanged":
    case "AgentAwaitingInput":
    case "AgentRespawned":
    case "AgentReaped":
      return null;
    case "ProjectCreated":
    case "ProjectConfigResolved":
      return { entity: "Project", id: event.project };
    case "GoalCreated":
    case "GoalPhaseSet":
    case "PlanRevised":
      return { entity: "Goal", id: event.goal };
    case "BeadCreated":
    case "BeadDependencyAdded":
    case "BeadAssigned":
    case "BeadStatusSet":
      return { entity: "Bead", id: event.bead };
    case "ConditionEmitted":
    case "ConditionResolved":
    case "GateWithheld":
    case "GateReleased":
    case "ReviewVerdictReached":
      return event.on;
    case "CostUpdated":
      return event.scope;
    default: {
      const _never: never = event;
      return _never;
    }
  }
}

/** Append a Fleet event to the bounded war-log ring and re-index provenance. */
export function appendWarLog(
  log: WarLogProjection,
  entry: WarLogEntry,
  capacity: number,
): WarLogProjection {
  const entries = [...log.entries, entry].slice(-capacity);
  const byCorrelation = new Map<CorrelationId, WarLogEntry[]>();
  for (const e of entries) {
    if (e.causedBy === null) continue;
    const group = byCorrelation.get(e.causedBy);
    if (group) group.push(e);
    else byCorrelation.set(e.causedBy, [e]);
  }
  return { entries, byCorrelation };
}
