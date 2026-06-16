// `useBreadcrumbs` — derives the canonical breadcrumb view-model from the current
// node (a `NodeLocation` the composition root reads off the route match). It is the
// glue between the pure `canonicalCrumbs` model (domain) and the relabel map
// (gateway presentation): each segment carries its display label, machine-truth id,
// the canonical-ancestor `location` (so the root can bind it to a navigate), and the
// current flag. It owns NO router coupling (no `@tanstack/*` in `hooks/`) — the root
// supplies the location and binds segment navigation.

import { useMemo } from "react";

import { canonicalCrumbs, type NodeLocation } from "../domain";
import { relabel } from "../gateway";

/** A breadcrumb segment view-model — label + id + the canonical-ancestor location. */
export type BreadcrumbSegment = {
  label: string;
  id: string | null;
  location: NodeLocation;
  isCurrent: boolean;
};

export type BreadcrumbVM = {
  segments: readonly BreadcrumbSegment[];
};

/** The canonical breadcrumb VM for the current node (labels via `relabel`, ids from params). */
export function useBreadcrumbs(location: NodeLocation): BreadcrumbVM {
  return useMemo(
    () => ({
      segments: canonicalCrumbs(location).map((crumb) => ({
        label: relabel(crumb.term),
        id: crumb.id,
        location: crumb.location,
        isCurrent: crumb.isCurrent,
      })),
    }),
    [location],
  );
}
