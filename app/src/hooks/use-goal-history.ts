// `useGoalHistory(project)` — the §13 Goal-History table view-model: it issues the
// `GoalHistory{project}` query and maps each `GoalHistoryEntry` to a resolved
// `GoalHistoryRowVM` (Type · Goal · Result · Cost · When), every label + treatment
// resolved through a pure `domain/` function. The props-only `<GoalHistoryTable>`
// renders it (desktop only, §29.9 — the route main decides placement).
//
// B-1: reads ONLY this project's `goal-history:{project}` slot (via `goalHistoryFromSlot`
// over its own `useSlot`) — never a flatten-every-`GoalHistory`-slot scan. `GoalHistoryEntry`
// carries no `project` field to re-filter on, so a whole-map read would leak another
// project's rows into this table; the per-slot read makes the scope structural.

import { useMemo } from "react";

import type { GoalHistoryEntry } from "@orc/protocol";
import { costRollupLabel, formatAge, goalHistoryFromSlot, goalHistoryQueryId } from "../domain";
import type { GoalHistoryRowVM } from "../view";
import { useQuery } from "./use-query";
import { useSlot } from "./use-slot";

export function useGoalHistory(project: string): GoalHistoryRowVM[] {
  const id = goalHistoryQueryId(project);
  useQuery({ id, kind: { query: "GoalHistory", project } });
  const entries = goalHistoryFromSlot(useSlot(id));
  // POINT-IN-TIME `when` (S2-1): `Date.now()` is captured in the memo, refreshed only when
  // the history slot changes — deliberate, and benign here, as a completed goal's relative
  // age ("3d ago") is a near-static historical fact, not a live counter.
  return useMemo(() => entries.map((e) => buildHistoryRow(e, Date.now())), [entries]);
}

/** Resolve a history entry to its row VM (every label + treatment via a pure function). */
function buildHistoryRow(entry: GoalHistoryEntry, now: number): GoalHistoryRowVM {
  const result = entry.merged
    ? { label: `merged · ${entry.pr_id ?? "merged"}`, treatment: "status-done" as const }
    : { label: "abandoned", treatment: "ink-tertiary" as const };
  const cost = costRollupLabel(entry.final_cost);
  return {
    goalId: entry.goal,
    type: entry.result,
    name: entry.name,
    result,
    cost: { label: cost.label, treatment: cost.treatment },
    when: formatAge(entry.at_ms, now),
  };
}
