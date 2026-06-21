// Pure selectors over the gateway's seeded `queryResults` map (a `Record<id,
// QueryResultKind>`). Projection reads flow through the gateway seed→fold→snapshot
// path — there is NO separate fetch/query idiom (the cut TanStack would re-introduce
// one). These narrow the `QueryResultKind` union by its `query` tag so the hooks read
// roster/beads/inbox/cost slices without any non-trivial logic in the hook body.
//
// Headless pure-TS: imports the wire *types* only (no React, no gateway).

import type {
  BeadView,
  Condition,
  CostFigure,
  DependencyEdge,
  DomainStatus,
  EntityRef,
  GoalHistoryEntry,
  GoalView,
  InboxEntry,
  ProjectId,
  ProjectView,
  QueryResultKind,
  RosterEntry,
  RunId,
} from "@orc/protocol";

import { entityRefEq } from "./dock";

/** The folded query-results map (keyed by `Query.id`); the gateway owns its shape. */
export type QueryResults = Readonly<Record<string, QueryResultKind>>;

// ── TWO reader shapes coexist; the SLOT narrowers are canonical (S2-3) ─────────
// The `*FromSlot` narrowers below (read by `useSlot(queryId(...))`, the id-keyed,
// referentially-stable shape — SF-1) are the canonical reader. The whole-map
// `rosterFrom`/`beadsFrom`/`dependenciesFrom`/`inboxFrom`/`beadForRun`/`costFigureFor`
// flatten EVERY matching result and PRE-DATE SF-1; they still serve the pre-SF-1 hooks
// (`use-bead-card`/`use-dock-source`/`use-inbox`/`use-dependency-graph`), which migrate to
// the slot shape per-hook in a future change (backend-follow-ups.md). **Do NOT extend the
// whole-map pattern in new code** — reach for a `*FromSlot` narrower + a `queryId` helper.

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

// ── Project §13 surface selectors — id-keyed SLOT narrowers ───────────────────
//
// These read a SINGLE seeded query slot (the hook owns the `Query.id` convention and
// reads `queryResults[id]` via its own `useProjection`, so each slot is an independently
// stable reference — the design's Risk #2 / SF-1: an unrelated cost-tick that spreads a
// fresh `queryResults` map no longer re-derives the whole bento). A slot is project- or
// goal-scoped by its query, so the narrower returns its payload verbatim — it does NOT
// re-scan/flatten the whole map (B-1: the old `goalHistoryFrom` flattened EVERY
// `GoalHistory` slot and silently discarded its `project` arg, leaking project B's rows
// into project A's table — `GoalHistoryEntry` has no `project` field to re-filter on).

/** A single seeded query slot, read by its `Query.id` (`undefined` until it lands). */
export type QuerySlot = QueryResultKind | undefined;

/** The `ProjectView` for an id within the seeded `Projects` slot, or `null`. */
export function projectFromSlot(slot: QuerySlot, id: ProjectId): ProjectView | null {
  return slot?.query === "Projects" ? (slot.projects.find((p) => p.id === id) ?? null) : null;
}

/** The goals in a project-scoped `Goals` slot (already scoped by the query). */
export function goalsFromSlot(slot: QuerySlot): readonly GoalView[] {
  return slot?.query === "Goals" ? slot.goals : EMPTY_GOALS;
}

/** The completed-goal history rows in a project-scoped `GoalHistory` slot (B-1: id-scoped). */
export function goalHistoryFromSlot(slot: QuerySlot): readonly GoalHistoryEntry[] {
  return slot?.query === "GoalHistory" ? slot.goals : EMPTY_HISTORY;
}

/** The open conditions + authoritative needs-you count in a project-scoped `Inbox` slot. */
export function inboxFromSlot(slot: QuerySlot): { items: readonly InboxEntry[]; needsYou: number } {
  return slot?.query === "Inbox" ? { items: slot.items, needsYou: slot.needs_you } : EMPTY_INBOX;
}

/** The beads in a goal-scoped `Beads` slot. */
export function beadsFromSlot(slot: QuerySlot): readonly BeadView[] {
  return slot?.query === "Beads" ? slot.beads : EMPTY_BEADS;
}

/** The roster entries in a goal-scoped `Roster` slot. */
export function rosterFromSlot(slot: QuerySlot): readonly RosterEntry[] {
  return slot?.query === "Roster" ? slot.entries : EMPTY_ROSTER;
}

/** The `CostFigure` in a scope-scoped `Cost` slot, or `null`. */
export function costFromSlot(slot: QuerySlot): CostFigure | null {
  return slot?.query === "Cost" ? slot.rollup.figure : null;
}

// Shared empty references so a missing slot keeps a STABLE identity (no fresh `[]` per
// render — preserves the per-slice referential-stability the SF-1 fix relies on).
const EMPTY_GOALS: readonly GoalView[] = [];
const EMPTY_HISTORY: readonly GoalHistoryEntry[] = [];
const EMPTY_BEADS: readonly BeadView[] = [];
const EMPTY_ROSTER: readonly RosterEntry[] = [];
const EMPTY_INBOX = { items: [] as readonly InboxEntry[], needsYou: 0 } as const;

/**
 * The goal's colored lifecycle state (M2) — a pure, table-tested derivation over the
 * **goal-owned** `GoalView` fields (`phase`/`review_round`/`withheld_gate`) + the goal's
 * own open conditions. A single goal's lifecycle state is authoritative on its own view
 * (the single-goal case — legitimately client-derived; NOT the §28 cross-project
 * orchestrator-owned "stalled" rollup).
 *
 * Every returned state has a goal-owned wire source, so none is invented (§28):
 *  - **Blocked** ← a withheld gate (`withheld_gate`) or an open `Blocked` condition.
 *  - **Paused** ← an open budget `Escalation` — the engine's budget circuit-breaker holds
 *    dispatch until spend drops/the cap is raised (the goal IS paused; not needs-you).
 *  - **Reviewing · R{n}** ← `phase === "Review"` with the authoritative `review_round`.
 *  - **Building** ← every other active phase.
 *
 * The codomain is a subset of `DomainStatus`, so the view reuses `statusToChip` (DRY).
 * Precedence (first match wins): Blocked (a withheld gate / open Blocked is a hard human
 * stop) > Paused (the budget circuit-breaker) > Reviewing > Building (S-13).
 */
export function goalStatusFrom(goal: GoalView, conditions: readonly Condition[]): DomainStatus {
  const open = conditions.filter((c) => c.on.entity === "Goal" && c.on.id === goal.id);
  if (goal.withheld_gate !== null || open.some((c) => c.kind === "Blocked")) {
    return { status: "Blocked" };
  }
  if (open.some((c) => c.kind === "Escalation" && c.cause === "Budget")) {
    return { status: "Paused" };
  }
  if (goal.phase === "Review") return { status: "Reviewing", round: goal.review_round };
  return { status: "Building" };
}
