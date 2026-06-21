// The query-id convention — the single contract between `useQuery` (issuance), `useSlot`
// (the per-slot read), and the gateway's auto-issued `RecentActivity` seed (S2-2). A
// query's `id` correlates its `QueryResult` into `queryResults[id]`; if an issuance site
// and a read site disagree by even a typo, the slot stays silently empty. Centralizing
// the id families here makes a mismatch a **compile error**, not a silently-empty slot —
// and gives the next Phase-5 surfaces one place to extend.
//
// Headless pure-TS over the wire scope types (no React, no gateway).

import type { EntityRef } from "@orc/protocol";

/** The all-projects roster slot (the `Projects` query has no scope). */
export const projectsQueryId = "projects";

export const goalsQueryId = (project: string): string => `goals:${project}`;
export const inboxQueryId = (project: string): string => `inbox:${project}`;
export const goalHistoryQueryId = (project: string): string => `goal-history:${project}`;
export const beadsQueryId = (goal: string): string => `beads:${goal}`;
export const rosterQueryId = (goal: string): string => `roster:${goal}`;

/** The cost slot for any entity scope (Run → Bead → Goal → Project → Workspace). */
export const costQueryId = (scope: EntityRef): string => `cost:${scope.entity}:${scope.id}`;

/** The BF-3 War-Log cold-seed slot the gateway auto-issues on a `(project, Fleet)` subscribe. */
export const recentActivityQueryId = (project: string): string => `recent-activity:${project}`;
