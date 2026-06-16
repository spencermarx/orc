// Pure selectors over the gateway's seeded `queryResults` map (a `Record<id,
// QueryResultKind>`). Projection reads flow through the gateway seed→fold→snapshot
// path — there is NO separate fetch/query idiom (the cut TanStack would re-introduce
// one). These narrow the `QueryResultKind` union by its `query` tag so the hooks read
// roster/beads/inbox/cost slices without any non-trivial logic in the hook body.
//
// Headless pure-TS: imports the wire *types* only (no React, no gateway).

import type {
  BeadView,
  CostFigure,
  DependencyEdge,
  EntityRef,
  InboxEntry,
  QueryResultKind,
  RosterEntry,
  RunId,
} from "@orc/protocol";

import { entityRefEq } from "./dock";

/** The folded query-results map (keyed by `Query.id`); the gateway owns its shape. */
export type QueryResults = Readonly<Record<string, QueryResultKind>>;

/** Every `Roster` result's entries, flattened (a fleet may seed several goal rosters). */
export function rosterFrom(results: QueryResults): RosterEntry[] {
  const out: RosterEntry[] = [];
  for (const r of Object.values(results)) if (r.query === "Roster") out.push(...r.entries);
  return out;
}

/** Every `Beads` result's rows, flattened. */
export function beadsFrom(results: QueryResults): BeadView[] {
  const out: BeadView[] = [];
  for (const r of Object.values(results)) if (r.query === "Beads") out.push(...r.beads);
  return out;
}

/** Every `Dependencies` result's edges, flattened (a fleet may seed several goals). */
export function dependenciesFrom(results: QueryResults): DependencyEdge[] {
  const out: DependencyEdge[] = [];
  for (const r of Object.values(results)) if (r.query === "Dependencies") out.push(...r.edges);
  return out;
}

/** The first `Inbox` result's items + its authoritative `needs_you` count. */
export function inboxFrom(results: QueryResults): { items: readonly InboxEntry[]; needsYou: number } {
  for (const r of Object.values(results)) {
    if (r.query === "Inbox") return { items: r.items, needsYou: r.needs_you };
  }
  return { items: [], needsYou: 0 };
}

/** The `BeadView` a run inhabits (roster join → bead row), or `null` if not resolvable. */
export function beadForRun(results: QueryResults, run: RunId): BeadView | null {
  const entry = rosterFrom(results).find((e) => e.run === run);
  if (!entry || entry.inhabits.entity !== "Bead") return null;
  return beadsFrom(results).find((b) => b.id === entry.inhabits.id) ?? null;
}

/** The rolled-up `CostFigure` for an entity scope (from a `Cost` result), or `null`. */
export function costFigureFor(results: QueryResults, scope: EntityRef): CostFigure | null {
  for (const r of Object.values(results)) {
    if (r.query === "Cost" && entityRefEq(r.rollup.scope, scope)) return r.rollup.figure;
  }
  return null;
}
