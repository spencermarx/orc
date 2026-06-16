// `DockSource` + the roster/reach derivations. The pure Domain decides only the
// **identity** (which arm; for `AgentRun`, the inhabiting run + its `runState`);
// the gateway hydrates `awaiting`/`stream` (the per-run `AwaitingKind` fold + the
// AgentStream ring), so the spec's composed `AgentRun{run, runState, awaiting,
// stream}` is the gateway result, not what this pure function returns alone.

import type {
  AgentRole,
  BeadView,
  EntityRef,
  MergeState,
  RosterEntry,
  RunId,
  RunState,
} from "@orc/protocol";

import type { Treatment } from "./treatments";

/** Roles that inhabit a conversational transcript (RootOrc/ProjectOrc are never launched). */
export type ConversationalRole = Exclude<AgentRole, "RootOrc" | "ProjectOrc">;

const CONVERSATIONAL_ROLES = {
  Captain: true,
  Engineer: true,
  Reviewer: true,
  Scout: true,
  BoardMember: true,
  ConflictResolver: true,
  // RootOrc / ProjectOrc are deliberately absent → excluded from `AgentRun`.
} as const satisfies Record<ConversationalRole, true>;

export function isConversationalRole(role: AgentRole): role is ConversationalRole {
  return role in CONVERSATIONAL_ROLES;
}

/** The Domain dock identity — the gateway composes the full `AgentRun` from this. */
export type DockSource =
  | { source: "AgentRun"; run: RunId; role: ConversationalRole; runState: RunState }
  | { source: "OrchestratorSurface" };

/** Structural equality for an `EntityRef` (adjacently-tagged: discriminant + id). */
export function entityRefEq(a: EntityRef, b: EntityRef): boolean {
  return a.entity === b.entity && a.id === b.id;
}

/** The roster derivation: which run inhabits an entity (Goal → its Captain, Bead → its assignee). */
export function inhabitantOf(entity: EntityRef, roster: readonly RosterEntry[]): RosterEntry | null {
  return roster.find((r) => entityRefEq(r.inhabits, entity)) ?? null;
}

/**
 * Decide the dock source for an entity. `AgentRun` **iff** an inhabiting run's role
 * is conversational; Workspace (Hub) / Project have no run and the orchestrator
 * roles are excluded → `OrchestratorSurface` (War Log + affordances + inbox).
 */
export function dockSourceFor(entity: EntityRef, roster: readonly RosterEntry[]): DockSource {
  const run = inhabitantOf(entity, roster);
  if (run && isConversationalRole(run.role)) {
    return { source: "AgentRun", run: run.run, role: run.role, runState: run.run_state };
  }
  return { source: "OrchestratorSurface" };
}

/** §9 Native vs Reach — the dock follows the reach target when set, else the native node. */
export function reachTarget(native: EntityRef, reach: EntityRef | null): EntityRef {
  return reach ?? native;
}

// ── Bead merge-state: the `MergeState` + a live `ConflictResolver` roster join the
// conflict-resolver card renders (conflicting / resolving / settled). ───────────
export type BeadMergeState = "None" | "Conflicting" | "Resolving" | "Settled";

export function beadMergeState(bead: BeadView, roster: readonly RosterEntry[]): BeadMergeState {
  const merge: MergeState | null = bead.merge;
  if (merge === null) return "None";
  if (merge === "Settled") return "Settled";
  // Merging: a live ConflictResolver inhabiting the bead means resolution is under way.
  const resolver = roster.find(
    (r) =>
      r.role === "ConflictResolver" &&
      r.inhabits.entity === "Bead" &&
      r.inhabits.id === bead.id &&
      r.run_state !== "Dead",
  );
  return resolver ? "Resolving" : "Conflicting";
}

/** A resolved conflict-resolver tag (label + role color) — `null` when no merge is in flight. */
export type MergeStateTag = { label: string; treatment: Treatment };

export function mergeStateTag(state: BeadMergeState): MergeStateTag | null {
  switch (state) {
    case "None":
      return null;
    case "Conflicting":
      return { label: "Conflict", treatment: "status-blocked" };
    case "Resolving":
      return { label: "Resolving", treatment: "status-resolving" };
    case "Settled":
      return { label: "Merged", treatment: "status-done" };
    default: {
      const _never: never = state;
      return _never;
    }
  }
}
