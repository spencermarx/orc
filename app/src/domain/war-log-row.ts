// The War-Log row label/treatment map — a total, `never`-defaulted function over the
// closed `EventKind` union, so a new wire event is a compile error here. The `useDock`
// hook maps each folded `WarLogEntry` to a row VM with this; the OrchestratorSurface
// dock renders the rows (BF-3: a cold War-Log is honestly empty — this only labels the
// entries that have actually arrived, never a fabricated seed).
//
// Headless pure-TS: imports the wire `EventKind` *type* only (no React, no gateway).

import type { EventKind } from "@orc/protocol";

import type { Treatment } from "./treatments";

/** A labelled War-Log row — the human verb + the color role the View resolves. */
export type WarLogRowLabel = { label: string; treatment: Treatment };

/**
 * The human label + color role for a Fleet event. Total over `EventKind` (exhaustive
 * `switch` + `never` default). The treatment names the event's domain register —
 * liveness (`state-*`), lifecycle (`status-*`/`ink-*`), conditions (`cond-*`), gates,
 * cost — never a raw class.
 */
export function warLogRowLabel(event: EventKind): WarLogRowLabel {
  switch (event.event) {
    case "DaemonReady":
      return { label: "Daemon ready", treatment: "ink-tertiary" };
    case "AgentSpawned":
      return { label: `${event.role} spawned`, treatment: "state-working" };
    case "AgentOutput":
      return { label: "Agent output", treatment: "ink-tertiary" };
    case "AgentRunStateChanged":
      return { label: `Run ${event.run_state.toLowerCase()}`, treatment: "state-idle" };
    case "AgentAwaitingInput":
      // The await now carries the option-bearing `detail`; its discriminant tag is the narrow kind
      // (the renderable `Menu` options stay deferred to the Phase-5 Session surface).
      return {
        label: `Awaiting ${event.detail.awaiting.toLowerCase()}`,
        treatment: "state-awaiting",
      };
    case "AgentRespawned":
      return { label: "Agent respawned", treatment: "state-stalled" };
    case "AgentReaped":
      return { label: "Agent reaped", treatment: "state-dead" };
    case "ProjectCreated":
      return { label: `Project ${event.name} created`, treatment: "ink-secondary" };
    case "ProjectConfigResolved":
      return { label: `Config resolved · ${event.posture}`, treatment: "ink-tertiary" };
    case "GoalCreated":
      return { label: `Goal ${event.name} created`, treatment: "ink-secondary" };
    case "BeadCreated":
      return { label: `Bead ${event.title} created`, treatment: "status-pending" };
    case "GoalPhaseSet":
      return { label: `Phase set ${event.phase}`, treatment: "status-building" };
    case "BeadDependencyAdded":
      return { label: "Dependency added", treatment: "ink-tertiary" };
    case "BeadAssigned":
      return { label: "Bead assigned", treatment: "status-building" };
    case "BeadStatusSet":
      return { label: `Bead status ${event.status.status.toLowerCase()}`, treatment: "status-building" };
    case "ConditionEmitted":
      return { label: `${event.kind} raised`, treatment: "cond-needs-you" };
    case "ConditionResolved":
      return { label: "Condition resolved", treatment: "status-done" };
    case "GateWithheld":
      return { label: `${event.kind} gate withheld`, treatment: "status-blocked" };
    case "GateReleased":
      return { label: `${event.kind} gate released`, treatment: "status-done" };
    case "CostUpdated":
      return { label: "Cost updated", treatment: "cost-known" };
    case "PlanRevised":
      return { label: "Plan revised", treatment: "status-reviewing" };
    case "ReviewVerdictReached":
      return { label: `Review · ${event.verdict} (R${event.round})`, treatment: "status-reviewing" };
    default: {
      const _never: never = event;
      return _never;
    }
  }
}
