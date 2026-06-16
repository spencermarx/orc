// The TanStack Router route tree — the shell-agnostic canonical hierarchy as URLs.
// SPA-only/no-SSR (ADR-021): a localhost daemon + WS push, client-only hydration via
// the gateway. The root route renders the shell composition root (`AppShell`, with the
// `<Outlet/>` in the main region); the five node routes are FLAT children of it (not
// nested), so exactly the current node's placeholder main renders. `createAppRouter`
// accepts an injected history so the golden nav / continuity tests drive it in memory.

import {
  createRootRoute,
  createRoute,
  createRouter,
  type RouterHistory,
} from "@tanstack/react-router";

import { AppShell } from "../shell/app-shell";
import { ROUTE_PATHS } from "./locations";
import { GoalMain, HubMain, InboxMain, ProjectMain, SessionMain } from "./mains";

const rootRoute = createRootRoute({ component: AppShell });

const hubRoute = createRoute({ getParentRoute: () => rootRoute, path: ROUTE_PATHS.hub, component: HubMain });
const inboxRoute = createRoute({ getParentRoute: () => rootRoute, path: ROUTE_PATHS.inbox, component: InboxMain });
const projectRoute = createRoute({ getParentRoute: () => rootRoute, path: ROUTE_PATHS.project, component: ProjectMain });
const goalRoute = createRoute({ getParentRoute: () => rootRoute, path: ROUTE_PATHS.goal, component: GoalMain });
const beadRoute = createRoute({ getParentRoute: () => rootRoute, path: ROUTE_PATHS.bead, component: SessionMain });

const routeTree = rootRoute.addChildren([hubRoute, inboxRoute, projectRoute, goalRoute, beadRoute]);

/** Build the app router (optionally over an injected history — used by the nav tests). */
export function createAppRouter(history?: RouterHistory) {
  return createRouter({ routeTree, history });
}

export type AppRouter = ReturnType<typeof createAppRouter>;

// Register the router type so `useNavigate`/`useParams`/`Link` are fully typed.
declare module "@tanstack/react-router" {
  interface Register {
    router: AppRouter;
  }
}
