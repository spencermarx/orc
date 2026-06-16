// `useNodeLocation` — the router-coupled read that recovers the current canonical
// `NodeLocation` from the active route (its params + pathname). It lives at the
// composition root (NOT in `hooks/`, which stays `@tanstack`-free): the root reads the
// location here and feeds it to the router-free `useBreadcrumbs`.

import { useParams, useRouterState } from "@tanstack/react-router";

import type { NodeLocation } from "../domain";
import { locationFromMatch } from "../routes/locations";

export function useNodeLocation(): NodeLocation {
  const params = useParams({ strict: false });
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  return locationFromMatch(params, pathname);
}
