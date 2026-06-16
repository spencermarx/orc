// The route ⇄ canonical-location bridge. The route PATHS are the canonical hierarchy
// encoded as URLs; `navTargetFor` maps a `NodeLocation` to a typed TanStack navigate
// target (for drilling / jumping / segment-click-back), and `locationFromMatch`
// recovers the `NodeLocation` from the active route's params + pathname (for the
// breadcrumb). The URL is always the canonical path of the current node.

import type { NodeLocation } from "../domain";

/** The canonical route paths — the path IS the hierarchy. */
export const ROUTE_PATHS = {
  hub: "/",
  inbox: "/inbox",
  project: "/p/$projectId",
  goal: "/p/$projectId/g/$goalId",
  bead: "/p/$projectId/g/$goalId/b/$beadId",
} as const;

/** A TanStack navigate target (`{ to, params }`) — the canonical route of a location. */
export type NavTarget =
  | { to: typeof ROUTE_PATHS.hub }
  | { to: typeof ROUTE_PATHS.inbox }
  | { to: typeof ROUTE_PATHS.project; params: { projectId: string } }
  | { to: typeof ROUTE_PATHS.goal; params: { projectId: string; goalId: string } }
  | { to: typeof ROUTE_PATHS.bead; params: { projectId: string; goalId: string; beadId: string } };

/** The canonical route of a node — used to drill, jump, or click a breadcrumb segment. */
export function navTargetFor(loc: NodeLocation): NavTarget {
  switch (loc.node) {
    case "Workspace":
      return { to: ROUTE_PATHS.hub };
    case "Inbox":
      return { to: ROUTE_PATHS.inbox };
    case "Project":
      return { to: ROUTE_PATHS.project, params: { projectId: loc.projectId } };
    case "Goal":
      return { to: ROUTE_PATHS.goal, params: { projectId: loc.projectId, goalId: loc.goalId } };
    case "Bead":
      return {
        to: ROUTE_PATHS.bead,
        params: { projectId: loc.projectId, goalId: loc.goalId, beadId: loc.beadId },
      };
    default: {
      const _never: never = loc;
      return _never;
    }
  }
}

/** The active-route params the canonical hierarchy can carry (all optional — depth-dependent). */
export type RouteParams = {
  projectId?: string;
  goalId?: string;
  beadId?: string;
};

/** Recover the canonical `NodeLocation` from the active route's params + pathname. */
export function locationFromMatch(params: RouteParams, pathname: string): NodeLocation {
  if (params.projectId && params.goalId && params.beadId) {
    return {
      node: "Bead",
      projectId: params.projectId,
      goalId: params.goalId,
      beadId: params.beadId,
    };
  }
  if (params.projectId && params.goalId) {
    return { node: "Goal", projectId: params.projectId, goalId: params.goalId };
  }
  if (params.projectId) {
    return { node: "Project", projectId: params.projectId };
  }
  if (pathname.startsWith(ROUTE_PATHS.inbox)) {
    return { node: "Inbox" };
  }
  return { node: "Workspace" };
}
