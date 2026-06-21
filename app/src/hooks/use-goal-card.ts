// `useGoalCard(goal, conditions)` — the per-goal card view-model. It is the
// SF-1 fix made structural: one instance per goal (the route renders a
// `<GoalCardContainer>` per goal), each reading ONLY its own per-slot references —
// `beads:{goal}` / `roster:{goal}` / `cost:Goal:{goal}` (its own fan-out) + the folded
// War-Log. So a per-goal cost tick re-derives exactly one card, not the whole bento (the
// design's named Risk #2). The project's open `conditions` are derived ONCE in `useGoals`
// (one `.map`, not N — S2-5) and passed down; the card filters them to its own goal.
//
// Every value is derived through a pure `domain/` function: the colored state via
// `goalStatusFrom` (M2, goal-owned), the feed via `goalActivityFrom` over the FOLDED
// War-Log (M1), the footer via the per-goal slots + `created_at` (M3). §28: the live
// count is THIS goal's non-Dead roster members at their native altitude — never a
// project/workspace "stalled" rollup.

import { useMemo } from "react";

import type { CostFigure, Condition, GoalView, RosterEntry } from "@orc/protocol";
import {
  beadsFromSlot,
  beadsQueryId,
  costFromSlot,
  costQueryId,
  costRollupLabel,
  formatAge,
  goalActivityFrom,
  goalStatusFrom,
  phaseProgress,
  rosterFromSlot,
  rosterQueryId,
  statusToChip,
  type WarLogProjection,
} from "../domain";
import type { GoalCardVM } from "../view";
import { useQuery } from "./use-query";
import { useSlot } from "./use-slot";
import { useWarLog } from "./use-war-log";

const UNAVAILABLE: CostFigure = { availability: "Unavailable" };

export function useGoalCard(goal: GoalView, conditions: readonly Condition[]): GoalCardVM {
  const goalId = goal.id;
  const beadsId = beadsQueryId(goalId);
  const rosterId = rosterQueryId(goalId);
  const costId = costQueryId({ entity: "Goal", id: goalId });

  // The per-goal fan-out (M3) — a bounded within-project fan-out; each card seeds its own
  // authoritative Beads/Roster/Cost.
  useQuery({ id: beadsId, kind: { query: "Beads", goal: goalId } });
  useQuery({ id: rosterId, kind: { query: "Roster", goal: goalId } });
  useQuery({ id: costId, kind: { query: "Cost", scope: { entity: "Goal", id: goalId } } });

  const beads = beadsFromSlot(useSlot(beadsId));
  const roster = rosterFromSlot(useSlot(rosterId));
  const figure = costFromSlot(useSlot(costId)) ?? UNAVAILABLE;
  const warLog = useWarLog();

  // The per-card memo invalidates on PER-OBJECT identity of its inputs (S2-10): each slot
  // narrower returns its slot's own stable reference (or a shared `EMPTY_*`), so the card
  // re-derives only when ITS goal / beads / roster / cost / conditions / warLog actually
  // change — not on an unrelated project tick. Do not "optimize" any dep to a primitive
  // key; the reference IS the change signal.
  return useMemo(
    () => buildGoalCardVM(goal, beads, roster, figure, conditions, warLog, Date.now()),
    [goal, beads, roster, figure, conditions, warLog],
  );
}

/** Resolve a goal to its card VM — every value via a pure `domain/` function. */
function buildGoalCardVM(
  goal: GoalView,
  beads: readonly { id: string }[],
  roster: readonly RosterEntry[],
  figure: CostFigure,
  conditions: readonly Condition[],
  warLog: WarLogProjection,
  now: number,
): GoalCardVM {
  const status = goalStatusFrom(goal, conditions);
  const chip = statusToChip(status);
  const variant = status.status === "Blocked" ? "blocked" : status.status === "Paused" ? "paused" : "active";
  const edgeTreatment = status.status === "Blocked" ? chip.treatment : null;

  const beadIds = beads.map((b) => b.id);
  // The per-goal live-run count: THIS goal's non-Dead roster members (the `Roster{goal}`
  // query is already goal-scoped — native altitude, never a project/workspace rollup).
  const live = roster.filter((e) => e.run_state !== "Dead").length;

  const cost = costRollupLabel(figure);
  const progress = phaseProgress(goal.phase);

  return {
    goalId: goal.id,
    name: goal.name,
    branch: goal.branch,
    variant,
    edgeTreatment,
    dotTreatment: chip.treatment,
    status: { label: chip.label, treatment: chip.treatment },
    phase: { total: progress.total, done: progress.done, treatment: chip.treatment },
    activity: goalActivityFrom(warLog, goal.id, beadIds),
    footer: {
      beads: beadIds.length,
      live,
      cost: { label: cost.label, treatment: cost.treatment },
      // POINT-IN-TIME age (S2-1): `Date.now()` is captured in the memo, so `age` reflects
      // the moment the card last re-derived — it does NOT tick live. Deliberate: a
      // monitoring card re-derives on every relevant change (War-Log/roster/cost), so its
      // age refreshes in practice; a global 60s `useNow` re-rendering every card was
      // rejected as overhead for a rarely-observed staleness (a card idle for >1m).
      age: formatAge(goal.created_at, now),
    },
  };
}
