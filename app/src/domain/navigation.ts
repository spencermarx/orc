// The canonical node hierarchy + the breadcrumb **canonical-path** model. PURE TS
// over the closed `ChromeTerm` vocabulary — no React, no router, no gateway. The
// `routes/` route tree mirrors this; this module is the SINGLE source of the
// invariant the breadcrumb honors:
//
//   the breadcrumb = the canonical ANCESTOR PATH of the current node
//   (NOT raw browser history).
//
// Drilling pushes a deeper canonical segment; jumping rewrites to the target's
// canonical path; clicking a segment navigates to that canonical ancestor. Each of
// those is just "navigate to the route of `crumb.location`" — so the back-stack is
// route-derived, never a parallel history list (route-derived was the apply-time
// mechanism choice; the invariant is fixed here). Exhaustively testable with zero I/O.

import type { EntityRef, ProjectId } from "@orc/protocol";

import type { ChromeTerm } from "./chrome";

/** A typed position in the canonical hierarchy — the discriminant + its machine-truth ids. */
export type NodeLocation =
  | { node: "Workspace" }
  | { node: "Inbox" }
  | { node: "Project"; projectId: string }
  | { node: "Goal"; projectId: string; goalId: string }
  | { node: "Bead"; projectId: string; goalId: string; beadId: string };

/** The node discriminant. */
export type NodeKind = NodeLocation["node"];

/**
 * A breadcrumb segment — the chrome term (label fodder for `relabel`), the
 * machine-truth id (`null` for the term-only Workspace/Inbox roots), the ancestor
 * location to navigate to (the in-app back affordance), and whether it is current.
 */
export type Crumb = {
  term: ChromeTerm;
  id: string | null;
  location: NodeLocation;
  isCurrent: boolean;
};

/** The chrome noun for a node kind (the relabelable term — never a machine-truth string). */
function termOf(node: NodeKind): ChromeTerm {
  switch (node) {
    case "Workspace":
      return "Workspace";
    case "Inbox":
      return "Inbox";
    case "Project":
      return "Project";
    case "Goal":
      return "Goal";
    case "Bead":
      return "Bead";
    default: {
      const _never: never = node;
      return _never;
    }
  }
}

/** The machine-truth id for a location (`null` for the term-only roots). */
function idOf(loc: NodeLocation): string | null {
  switch (loc.node) {
    case "Workspace":
    case "Inbox":
      return null;
    case "Project":
      return loc.projectId;
    case "Goal":
      return loc.goalId;
    case "Bead":
      return loc.beadId;
    default: {
      const _never: never = loc;
      return _never;
    }
  }
}

/**
 * The canonical ancestor chain of a node, Workspace-rooted, current node last. Every
 * chain starts at the Workspace; Inbox is a direct Workspace child; Project → Goal →
 * Bead is the entity spine. This is the breadcrumb's structural truth.
 */
export function canonicalChain(loc: NodeLocation): NodeLocation[] {
  const workspace: NodeLocation = { node: "Workspace" };
  switch (loc.node) {
    case "Workspace":
      return [workspace];
    case "Inbox":
      return [workspace, { node: "Inbox" }];
    case "Project":
      return [workspace, { node: "Project", projectId: loc.projectId }];
    case "Goal":
      return [
        workspace,
        { node: "Project", projectId: loc.projectId },
        { node: "Goal", projectId: loc.projectId, goalId: loc.goalId },
      ];
    case "Bead":
      return [
        workspace,
        { node: "Project", projectId: loc.projectId },
        { node: "Goal", projectId: loc.projectId, goalId: loc.goalId },
        { node: "Bead", projectId: loc.projectId, goalId: loc.goalId, beadId: loc.beadId },
      ];
    default: {
      const _never: never = loc;
      return _never;
    }
  }
}

/**
 * The deepest entity a location addresses — the dock's **native** node (§9). The
 * term-only roots (Workspace/Inbox) have no specific entity id on the route → `null`
 * (the dock falls back to the workspace OrchestratorSurface).
 */
export function entityRefForLocation(loc: NodeLocation): EntityRef | null {
  switch (loc.node) {
    case "Workspace":
    case "Inbox":
      return null;
    case "Project":
      return { entity: "Project", id: loc.projectId };
    case "Goal":
      return { entity: "Goal", id: loc.goalId };
    case "Bead":
      return { entity: "Bead", id: loc.beadId };
    default: {
      const _never: never = loc;
      return _never;
    }
  }
}

/** The project a location belongs to (`null` for the project-less Workspace/Inbox roots). */
export function projectIdForLocation(loc: NodeLocation): ProjectId | null {
  switch (loc.node) {
    case "Workspace":
    case "Inbox":
      return null;
    case "Project":
    case "Goal":
    case "Bead":
      return loc.projectId;
    default: {
      const _never: never = loc;
      return _never;
    }
  }
}

/** The breadcrumb model: the canonical ancestor path of `loc`, current segment last. */
export function canonicalCrumbs(loc: NodeLocation): Crumb[] {
  const chain = canonicalChain(loc);
  const lastIndex = chain.length - 1;
  return chain.map((l, i) => ({
    term: termOf(l.node),
    id: idOf(l),
    location: l,
    isCurrent: i === lastIndex,
  }));
}
