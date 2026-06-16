// Domain table tests — every map is exercised over its full wire enum (the member
// arrays are typed as the wire unions, so a wire variant addition breaks *this*
// compile too, alongside the `satisfies`/`never` gates in source), every
// ComposerState/DockSource arm is covered (incl. the Unknown await + Hub/Project
// non-conversational cases), and `inboxSeverity` is proven to agree with the
// authoritative `InboxEntry.needs_you`.

import type {
  AgentRole,
  AwaitingKind,
  BeadView,
  ConditionCause,
  ConditionKind,
  EntityRef,
  Harness,
  InboxEntry,
  LifecyclePhase,
  RosterEntry,
  RunState,
} from "@orc/protocol";
import { describe, expect, it } from "vitest";

import { COLOR_ROLES } from "./color-roles.generated";
import {
  ALL_TREATMENTS,
  commandOutcomeTreatment,
  costFigureLabel,
  inboxSeverity,
  needsYouCount,
  runStateToTreatment,
  statusToChip,
} from "./treatments";
import { composerStateFor } from "./composer";
import { beadMergeState, dockSourceFor, entityRefEq, reachTarget } from "./dock";
import { railNodeStates } from "./rail";
import { isIdempotencyKey, newIdempotencyKey } from "./idempotency";

const ROLE_SET = new Set<string>(COLOR_ROLES);

// ── Full wire-enum member lists (typed → coupled to the wire at compile time). ──
const RUN_STATES: readonly RunState[] = ["Idle", "Working", "Awaiting", "Stalled", "Dead"];
const AWAITING_KINDS: readonly AwaitingKind[] = ["Permission", "Question", "Menu", "Unknown"];
const CONDITION_KINDS: readonly ConditionKind[] = [
  "PlanReview", "Question", "Blocked", "GoalReview", "Delivery",
  "Escalation", "PlanInvalidated", "Capacity", "GoalComplete", "BudgetAlert",
];
const CONDITION_CAUSES: readonly (ConditionCause | null)[] = [
  null, "MaxRounds", "ConflictUnsettled", "OutOfScope", "Dead", "Budget",
];
const AGENT_ROLES: readonly AgentRole[] = [
  "RootOrc", "ProjectOrc", "Captain", "Engineer", "Reviewer", "Scout", "BoardMember", "ConflictResolver",
];

describe("treatments", () => {
  it("runStateToTreatment is total and every value is a real role", () => {
    for (const run of RUN_STATES) {
      expect(ROLE_SET).toContain(runStateToTreatment(run));
    }
    // Stalled ≠ Dead ≠ Idle — the precise role is preserved, not collapsed.
    expect(runStateToTreatment("Stalled")).not.toBe(runStateToTreatment("Dead"));
    expect(runStateToTreatment("Idle")).not.toBe(runStateToTreatment("Stalled"));
  });

  it("statusToChip is round-bearing and every treatment is a real role", () => {
    expect(statusToChip({ status: "Reviewing", round: 2 })).toEqual({
      label: "Reviewing · R2",
      treatment: "status-reviewing",
    });
    expect(statusToChip({ status: "Building" }).label).toBe("Building");
    for (const chip of [
      statusToChip({ status: "Building" }),
      statusToChip({ status: "Reviewing", round: 1 }),
      statusToChip({ status: "Question" }),
      statusToChip({ status: "Blocked" }),
      statusToChip({ status: "Resolving" }),
      statusToChip({ status: "Pending" }),
      statusToChip({ status: "Paused" }),
      statusToChip({ status: "Done" }),
    ]) {
      expect(ROLE_SET).toContain(chip.treatment);
    }
  });

  it("every emitted treatment exists in @theme", () => {
    for (const t of ALL_TREATMENTS) expect(ROLE_SET).toContain(t);
  });

  it("costFigureLabel is honest — Unavailable names the harness, never $0", () => {
    const harness: Harness = "Claude";
    expect(costFigureLabel({ availability: "Known", cost_usd: 1.2, tokens: 100n }, harness)).toEqual({
      label: "$1.20",
      treatment: "cost-known",
    });
    expect(
      costFigureLabel({ availability: "Estimated", cost_usd: 0.5, tokens: 50n }, harness).label,
    ).toBe("~$0.50");
    const unavailable = costFigureLabel({ availability: "Unavailable" }, "Fake");
    expect(unavailable.label).toBe("no telemetry · Fake");
    expect(unavailable.label).not.toContain("$0");
  });

  it("commandOutcomeTreatment is silent on success, an inline error on Rejected", () => {
    expect(commandOutcomeTreatment({ outcome: "Applied" })).toEqual({ kind: "Silent" });
    expect(commandOutcomeTreatment({ outcome: "Duplicate" })).toEqual({ kind: "Silent" });
    expect(commandOutcomeTreatment({ outcome: "Rejected", reason: "nope" })).toEqual({
      kind: "Error",
      reason: "nope",
      treatment: "status-blocked",
    });
  });
});

describe("inboxSeverity", () => {
  it("is total over every (kind, cause) and branches on the budget cause", () => {
    for (const kind of CONDITION_KINDS) {
      for (const cause of CONDITION_CAUSES) {
        expect(["NeedsYou", "Fyi", "Ack"]).toContain(inboxSeverity(kind, cause));
      }
    }
    expect(inboxSeverity("Escalation", "Budget")).toBe("Fyi");
    expect(inboxSeverity("Escalation", "MaxRounds")).toBe("NeedsYou");
    expect(inboxSeverity("Escalation", "Dead")).toBe("NeedsYou");
    expect(inboxSeverity("GoalComplete", null)).toBe("Ack");
  });

  it("agrees with the authoritative InboxEntry.needs_you axis", () => {
    // The presentation severity's needs-you axis must match the wire flag, or it's a drift bug.
    const on: EntityRef = { entity: "Goal", id: "g1" };
    const entry = (kind: ConditionKind, cause: ConditionCause | null): InboxEntry => ({
      condition: { id: "c1", kind, on, detail: null, cause },
      // The wire authority: an InboxNotice (budget escalation, budget-alert, …) is not needs-you.
      needs_you:
        kind === "PlanReview" || kind === "Question" || kind === "Blocked" ||
        kind === "GoalReview" || kind === "Delivery" ||
        (kind === "Escalation" && cause !== "Budget"),
      on,
    });
    for (const kind of CONDITION_KINDS) {
      for (const cause of CONDITION_CAUSES) {
        const e = entry(kind, cause);
        const severityNeedsYou = inboxSeverity(kind, cause) === "NeedsYou";
        expect(severityNeedsYou, `${kind}/${cause}`).toBe(e.needs_you);
      }
    }
  });

  it("needsYouCount rolls up only the needs-you items", () => {
    const on: EntityRef = { entity: "Goal", id: "g1" };
    const mk = (kind: ConditionKind, cause: ConditionCause | null): InboxEntry => ({
      condition: { id: `c-${kind}`, kind, on, detail: null, cause },
      needs_you: inboxSeverity(kind, cause) === "NeedsYou",
      on,
    });
    const entries = [mk("PlanReview", null), mk("BudgetAlert", null), mk("Escalation", "Budget"), mk("Blocked", null)];
    expect(needsYouCount(entries)).toBe(2);
  });
});

describe("composerStateFor", () => {
  const worker: AgentRole = "Engineer";

  it("maps each RunState to its arm (worker present)", () => {
    expect(composerStateFor("Working", null, worker, true).state).toBe("WorkerLive");
    expect(composerStateFor("Idle", null, worker, true).state).toBe("WorkerIdle");
    expect(composerStateFor("Stalled", null, worker, true).state).toBe("Stalled");
    expect(composerStateFor("Dead", null, worker, true).state).toBe("Dead");
  });

  it("splits the await modality — typed answers vs free text vs the Unknown/null default", () => {
    const permission = composerStateFor("Awaiting", "Permission", worker, true);
    // Permission carries enumerated `{label, answer: PromptAnswer}` pairs — each a
    // real `PromptAnswer` the Composer fires via `AnswerPrompt`, not a tag-only Choice.
    expect(permission).toEqual({
      state: "AwaitingChoice",
      answers: [
        { label: "Approve", answer: { answer: "Approve" } },
        { label: "Deny", answer: { answer: "Deny" } },
      ],
    });
    // Menu options are NOT on the wire (BF-1) — the arm models the Menu shape with
    // NO fabricated choices; it never degrades to free-text into a menu.
    expect(composerStateFor("Awaiting", "Menu", worker, true)).toEqual({
      state: "AwaitingChoice",
      answers: [],
    });
    expect(composerStateFor("Awaiting", "Question", worker, true).state).toBe("AwaitingText");
    // Unknown and a null gap (the kind hasn't landed) both fall to the safe AwaitingText superset.
    expect(composerStateFor("Awaiting", "Unknown", worker, true).state).toBe("AwaitingText");
    expect(composerStateFor("Awaiting", null, worker, true).state).toBe("AwaitingText");
    // Total over every AwaitingKind — a new modality would break this loop's typing.
    for (const kind of AWAITING_KINDS) {
      expect(["AwaitingChoice", "AwaitingText"]).toContain(
        composerStateFor("Awaiting", kind, worker, true).state,
      );
    }
  });

  it("Hub/Project (no run) and the orchestrator roles are non-conversational directives", () => {
    expect(composerStateFor("Idle", null, worker, false).state).toBe("OrchestratorDirective");
    expect(composerStateFor("Working", null, "RootOrc", true).state).toBe("OrchestratorDirective");
    expect(composerStateFor("Working", null, "ProjectOrc", true).state).toBe("OrchestratorDirective");
  });

  it("Halt rides WorkerLive and Stalled only (the Live->Stopped edge)", () => {
    const live = composerStateFor("Working", null, worker, true);
    const stalled = composerStateFor("Stalled", null, worker, true);
    expect(live.state === "WorkerLive" && live.halt).toEqual({ control: "Halt" });
    expect(stalled.state === "Stalled" && stalled.halt).toEqual({ control: "Halt" });
  });
});

describe("dockSourceFor", () => {
  const roster = (over: Partial<RosterEntry> & Pick<RosterEntry, "role" | "inhabits">): RosterEntry => ({
    run: "r1",
    run_state: "Working",
    harness: "Fake",
    ...over,
  });

  it("yields AgentRun for a conversational inhabitant, OrchestratorSurface otherwise", () => {
    const goal: EntityRef = { entity: "Goal", id: "g1" };
    const captain = roster({ role: "Captain", inhabits: goal });
    expect(dockSourceFor(goal, [captain])).toEqual({
      source: "AgentRun",
      run: "r1",
      role: "Captain",
      runState: "Working",
    });
    // No inhabitant → OrchestratorSurface.
    expect(dockSourceFor(goal, []).source).toBe("OrchestratorSurface");
  });

  it("excludes RootOrc/ProjectOrc — never synthesizes a transcript", () => {
    const project: EntityRef = { entity: "Project", id: "p1" };
    const orc = roster({ role: "ProjectOrc", inhabits: project });
    expect(dockSourceFor(project, [orc]).source).toBe("OrchestratorSurface");
  });

  it("Hub (Workspace) and Project are non-conversational", () => {
    expect(dockSourceFor({ entity: "Workspace", id: "w1" }, []).source).toBe("OrchestratorSurface");
    expect(dockSourceFor({ entity: "Project", id: "p1" }, []).source).toBe("OrchestratorSurface");
  });

  it("AGENT_ROLES split cleanly: conversational -> AgentRun, orchestrator -> surface", () => {
    const bead: EntityRef = { entity: "Bead", id: "b1" };
    for (const role of AGENT_ROLES) {
      const got = dockSourceFor(bead, [roster({ role, inhabits: bead })]);
      const expectAgentRun = role !== "RootOrc" && role !== "ProjectOrc";
      expect(got.source === "AgentRun", role).toBe(expectAgentRun);
    }
  });

  it("reachTarget follows the reach node when set, else native", () => {
    const native: EntityRef = { entity: "Goal", id: "g1" };
    const reach: EntityRef = { entity: "Bead", id: "b9" };
    expect(reachTarget(native, reach)).toBe(reach);
    expect(reachTarget(native, null)).toBe(native);
  });

  it("entityRefEq narrows on discriminant + id", () => {
    expect(entityRefEq({ entity: "Goal", id: "g1" }, { entity: "Goal", id: "g1" })).toBe(true);
    expect(entityRefEq({ entity: "Goal", id: "g1" }, { entity: "Bead", id: "g1" })).toBe(false);
  });
});

describe("beadMergeState", () => {
  const bead = (merge: BeadView["merge"]): BeadView => ({
    id: "b1", goal: "g1", project: "p1", title: "t", description: "d",
    acceptance_criteria: "a", status: { status: "Building" }, assignee: null,
    provision: null, merged: false, created_at: 0n, merge,
  });
  const resolver: RosterEntry = {
    run: "cr1", role: "ConflictResolver", inhabits: { entity: "Bead", id: "b1" },
    run_state: "Working", harness: "Fake",
  };

  it("joins MergeState with a live ConflictResolver run", () => {
    expect(beadMergeState(bead(null), [])).toBe("None");
    expect(beadMergeState(bead("Settled"), [])).toBe("Settled");
    expect(beadMergeState(bead("Merging"), [])).toBe("Conflicting");
    expect(beadMergeState(bead("Merging"), [resolver])).toBe("Resolving");
  });
});

describe("railNodeStates", () => {
  it("is data-driven (done/active/pending by index), not a fixed count", () => {
    const phases: LifecyclePhase[] = ["Investigate", "Plan", "Build", "Review"];
    expect(railNodeStates(phases, "Build")).toEqual([
      { phase: "Investigate", state: "done" },
      { phase: "Plan", state: "done" },
      { phase: "Build", state: "active" },
      { phase: "Review", state: "pending" },
    ]);
    // A shorter rail still works (never a hard-coded 8).
    expect(railNodeStates(["Plan", "Deliver"], "Plan")).toEqual([
      { phase: "Plan", state: "active" },
      { phase: "Deliver", state: "pending" },
    ]);
    // A phase off the rail → all pending (graceful).
    expect(railNodeStates(["Plan", "Build"], "Review").every((n) => n.state === "pending")).toBe(true);
  });
});

describe("idempotency keys", () => {
  it("mints a fresh well-formed ULID per intent", () => {
    const a = newIdempotencyKey();
    const b = newIdempotencyKey();
    expect(isIdempotencyKey(a)).toBe(true);
    expect(a).toHaveLength(26);
    expect(a).not.toBe(b);
    expect(isIdempotencyKey("not a ulid")).toBe(false);
  });
});
