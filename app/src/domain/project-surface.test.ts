// The Project §13 surface selectors — pure, table-driven, zero I/O. Covers the id-keyed
// slot narrowers (projectFromSlot / goalsFromSlot / goalHistoryFromSlot — B-1: a slot is
// already project-scoped, so the narrower NEVER flattens the whole map), the M2 goal
// colored-state mapping (goalStatusFrom, every arm pinned to a goal-owned source), and the
// M1 embedded activity feed (goalActivityFrom over the FOLDED War-Log).

import type {
  Condition,
  GoalView,
  ProjectView,
  QueryResultKind,
} from "@orc/protocol";
import { describe, expect, it } from "vitest";

import {
  mergeWarLog,
  EMPTY_WAR_LOG,
  entityForEvent,
  goalActivityFrom,
  goalHistoryFromSlot,
  goalStatusFrom,
  goalsFromSlot,
  projectFromSlot,
  type WarLogProjection,
} from ".";

const P = "proj-1";

const goal = (over: Partial<GoalView> = {}): GoalView => ({
  id: "g1",
  project: P,
  name: "Ship it",
  branch: "feat/g1",
  phase: "Build",
  created_at: 0n,
  review_round: 0,
  involve: { plan: null, goal_review: null, delivery: null },
  withheld_gate: null,
  ...over,
});

const projectView: ProjectView = {
  id: P,
  workspace: "ws-1",
  name: "Orc",
  autonomy: "Interactive",
  kind: "real",
  repo_path: "/repo",
  worktree_root: "/repo/.worktrees",
  default_branch: "main",
};

const cond = (kind: Condition["kind"], on: Condition["on"], cause: Condition["cause"] = null): Condition => ({
  id: `c-${kind}`,
  kind,
  on,
  detail: null,
  cause,
});

const historyEntry = (goalId: string, prId: string): QueryResultKind => ({
  query: "GoalHistory",
  goals: [
    {
      goal: goalId,
      name: "Done",
      result: "Delivered",
      merged: true,
      pr_id: prId,
      final_cost: { availability: "Known", cost_usd: 5, tokens: 100n },
      at_ms: 1n,
    },
  ],
});

describe("slot narrowers (projectFromSlot / goalsFromSlot / goalHistoryFromSlot)", () => {
  it("selects the project by id within a Projects slot", () => {
    const slot: QueryResultKind = { query: "Projects", projects: [projectView] };
    expect(projectFromSlot(slot, P)?.name).toBe("Orc");
    expect(projectFromSlot(slot, "nope")).toBeNull();
    expect(projectFromSlot(undefined, P)).toBeNull();
  });

  it("returns a Goals slot's rows verbatim (the slot is already project-scoped)", () => {
    const slot: QueryResultKind = { query: "Goals", goals: [goal({ id: "g1" }), goal({ id: "g2" })] };
    expect(goalsFromSlot(slot).map((g) => g.id)).toEqual(["g1", "g2"]);
    expect(goalsFromSlot(undefined)).toEqual([]);
  });

  it("B-1: reads ONLY its own GoalHistory slot — another project's slot never bleeds in", () => {
    // The HOOK reads `queryResults["goal-history:" + project]`; the narrower sees just that
    // slot. Project A's narrower never touches Project B's slot, so B's rows cannot leak.
    const slotA = historyEntry("a0", "PR-A");
    const slotB = historyEntry("b0", "PR-B");
    expect(goalHistoryFromSlot(slotA).map((g) => g.pr_id)).toEqual(["PR-A"]);
    expect(goalHistoryFromSlot(slotB).map((g) => g.pr_id)).toEqual(["PR-B"]);
    // A wrong-kind / absent slot is honestly empty, never a flatten of every history.
    expect(goalHistoryFromSlot({ query: "Goals", goals: [] })).toEqual([]);
    expect(goalHistoryFromSlot(undefined)).toEqual([]);
  });
});

describe("goalStatusFrom — every arm has a goal-owned source (M2/§28)", () => {
  const G = (over?: Partial<GoalView>) => goal(over);
  const on = { entity: "Goal", id: "g1" } as const;

  it("Building for an active phase with no gate/condition", () => {
    expect(goalStatusFrom(G({ phase: "Build" }), [])).toEqual({ status: "Building" });
  });

  it("Reviewing · R{n} from phase Review + review_round", () => {
    expect(goalStatusFrom(G({ phase: "Review", review_round: 2 }), [])).toEqual({
      status: "Reviewing",
      round: 2,
    });
  });

  it("Blocked from a withheld gate", () => {
    expect(goalStatusFrom(G({ withheld_gate: "GoalReview" }), [])).toEqual({ status: "Blocked" });
  });

  it("Blocked from an open Blocked condition", () => {
    expect(goalStatusFrom(G(), [cond("Blocked", on)])).toEqual({ status: "Blocked" });
  });

  it("Paused from an open budget Escalation (the circuit-breaker holds dispatch)", () => {
    expect(goalStatusFrom(G(), [cond("Escalation", on, "Budget")])).toEqual({ status: "Paused" });
  });

  it("a condition on a DIFFERENT goal does not bleed in", () => {
    const other = { entity: "Goal", id: "g2" } as const;
    expect(goalStatusFrom(G(), [cond("Blocked", other)])).toEqual({ status: "Building" });
  });

  it("a withheld gate dominates a budget pause", () => {
    expect(
      goalStatusFrom(G({ withheld_gate: "Plan" }), [cond("Escalation", on, "Budget")]),
    ).toEqual({ status: "Blocked" });
  });
});

describe("goalActivityFrom — the FOLDED War-Log filtered to the goal + its beads (M1)", () => {
  const fold = (...entries: { seq: number; event: Parameters<typeof entityForEvent>[0] }[]): WarLogProjection => {
    let log = EMPTY_WAR_LOG;
    for (const e of entries) {
      log = mergeWarLog(
        log,
        {
          seq: e.seq,
          topic: { topic: "Fleet" },
          event: e.event,
          entity: entityForEvent(e.event),
          causedBy: null,
        },
        100,
      );
    }
    return log;
  };

  it("keeps only the goal's + its beads' entries, newest-first", () => {
    const log = fold(
      { seq: 1, event: { event: "GoalPhaseSet", goal: "g1", phase: "Build" } },
      { seq: 2, event: { event: "BeadStatusSet", bead: "b1", status: { status: "Building" } } },
      { seq: 3, event: { event: "GoalPhaseSet", goal: "other", phase: "Build" } },
      { seq: 4, event: { event: "BeadStatusSet", bead: "bX", status: { status: "Done" } } },
    );
    const rows = goalActivityFrom(log, "g1", ["b1"]);
    expect(rows.map((r) => r.text)).toEqual(["Bead status building", "Phase set Build"]);
    expect(rows.every((r) => r.glyph !== undefined)).toBe(true);
  });

  it("is honestly empty when nothing matches the goal", () => {
    const log = fold({ seq: 1, event: { event: "GoalPhaseSet", goal: "other", phase: "Build" } });
    expect(goalActivityFrom(log, "g1", [])).toEqual([]);
  });
});
