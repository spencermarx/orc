// The pure-reducer lane: fold over synthetic frames, deterministic, no socket. Covers
// gap / out-of-order / duplicate / Resync-mid-stream / ephemeral-reconnect-seam /
// caused_by pass-through / the G2 AwaitingKind fold / Roster seed / CommandResult.

import type {
  CorrelationId,
  EventKind,
  ProjectId,
  RosterEntry,
  ServerMessage,
  Topic,
} from "@orc/protocol";
import { describe, expect, it } from "vitest";

import { fold, initialFoldState, pairKey, type FoldResult, type FoldState } from "./fold";
import { entityForEvent } from "../domain";

const P: ProjectId = "proj-system";
const FLEET: Topic = { topic: "Fleet" };
const stream = (run: string): Topic => ({ topic: "AgentStream", run });

const snapshot = (topic: Topic, seq: number): ServerMessage => ({
  type: "Snapshot",
  data: { project: P, topic, seq },
});
const delta = (
  topic: Topic,
  seq: number,
  event: EventKind,
  caused_by: CorrelationId | null = null,
): ServerMessage => ({ type: "Delta", data: { project: P, topic, seq, event, caused_by } });
const fleet = (seq: number, event: EventKind, caused_by: CorrelationId | null = null) =>
  delta(FLEET, seq, event, caused_by);
const output = (run: string, seq: number, bytes: string) =>
  delta(stream(run), seq, { event: "AgentOutput", run, bytes });

/** Fold a sequence of frames from the initial state, collecting all outbound messages. */
function run(...msgs: ServerMessage[]): { state: FoldState; outbound: FoldResult["outbound"][number][] } {
  let state: FoldState = initialFoldState;
  const out: FoldResult["outbound"][number][] = [];
  for (const msg of msgs) {
    const r = fold(state, msg);
    state = r.state;
    out.push(...r.outbound);
  }
  return { state, outbound: out };
}

describe("fold — Fleet roster", () => {
  it("folds spawn -> state-change -> the G2 AwaitingKind, in order", () => {
    const { state } = run(
      snapshot(FLEET, 0),
      fleet(1, { event: "AgentSpawned", run: "r1", role: "Engineer", harness: "Fake" }),
      fleet(2, { event: "AgentRunStateChanged", run: "r1", run_state: "Awaiting" }),
      fleet(3, { event: "AgentAwaitingInput", run: "r1", detail: { awaiting: "Permission" } }),
    );
    expect(state.runs.r1).toEqual({
      run: "r1",
      role: "Engineer",
      harness: "Fake",
      runState: "Awaiting",
      awaiting: "Permission", // G2: folded so AwaitingChoice is reachable
    });
  });

  it("reaping marks the run Dead (kept for the dock)", () => {
    const { state } = run(
      snapshot(FLEET, 0),
      fleet(1, { event: "AgentSpawned", run: "r1", role: "Reviewer", harness: "Fake" }),
      fleet(2, { event: "AgentReaped", run: "r1" }),
    );
    expect(state.runs.r1?.runState).toBe("Dead");
  });

  it("seeds the roster from a Roster QueryResult", () => {
    const entries: RosterEntry[] = [
      { run: "r2", role: "Captain", inhabits: { entity: "Goal", id: "g1" }, run_state: "Working", harness: "Fake" },
    ];
    const { state } = run({ type: "QueryResult", data: { id: "q1", kind: { query: "Roster", entries } } });
    expect(state.runs.r2?.role).toBe("Captain");
    expect(state.queryResults.q1?.query).toBe("Roster");
  });
});

describe("fold — Seq gap detection (Fleet, durable)", () => {
  it("re-Subscribes from the last cursor on a gap, never silently absorbing it", () => {
    const { state, outbound } = run(
      snapshot(FLEET, 0),
      fleet(1, { event: "DaemonReady", version: "1" }),
      // seq jumps 1 -> 3 (seq 2 lost): a gap.
      fleet(3, { event: "GoalCreated", goal: "g1", project: P, name: "n", branch: "b", phase: "Plan", involve: {} as never, planning_seed: null }),
    );
    expect(outbound).toContainEqual({ type: "Subscribe", data: { project: P, topic: FLEET, from: 1 } });
    // The out-of-order delta is NOT folded — the replay will deliver seq 2 then 3.
    expect(state.warLog.entries.map((e) => e.seq)).toEqual([1]);
  });

  it("ignores a duplicate / already-folded delta", () => {
    const { state, outbound } = run(
      snapshot(FLEET, 0),
      fleet(1, { event: "DaemonReady", version: "1" }),
      fleet(1, { event: "DaemonReady", version: "1" }), // duplicate
    );
    expect(outbound).toHaveLength(0);
    expect(state.warLog.entries).toHaveLength(1);
  });

  it("handles a Resync mid-stream by re-Subscribing from `from`", () => {
    const { outbound, state } = run(
      snapshot(FLEET, 0),
      fleet(1, { event: "DaemonReady", version: "1" }),
      { type: "Resync", data: { project: P, topic: FLEET, from: 1 } },
    );
    expect(outbound).toContainEqual({ type: "Subscribe", data: { project: P, topic: FLEET, from: 1 } });
    expect(state.cursors[pairKey(P, FLEET)]).toBe(1);
  });
});

describe("fold — AgentStream (ephemeral, bounded ring)", () => {
  it("appends chunks and shows an honest seam on a gap (bytes are gone)", () => {
    const { state } = run(
      output("r1", 1, "fake-agent ready\n"),
      output("r1", 3, "done thinking\n"), // a dropped chunk (seq 2) -> reconnect seam
    );
    const ring = state.streams.r1!;
    expect(ring.chunks).toEqual(["fake-agent ready\n", "done thinking\n"]);
    expect(ring.reconnected).toBe(true); // never a false-complete buffer
  });

  it("a Resync on AgentStream marks the seam and does not re-Subscribe", () => {
    const { state, outbound } = run(
      output("r1", 1, "hello"),
      { type: "Resync", data: { project: P, topic: stream("r1"), from: 1 } },
    );
    expect(outbound).toHaveLength(0); // ephemeral — no durable replay
    expect(state.streams.r1?.reconnected).toBe(true);
  });
});

describe("fold — War-Log provenance", () => {
  it("passes caused_by through as provenance and indexes by correlation", () => {
    const corr: CorrelationId = "corr-1";
    const { state } = run(
      snapshot(FLEET, 0),
      fleet(1, { event: "GateReleased", kind: "Plan", on: { entity: "Goal", id: "g1" } }, corr),
      fleet(2, { event: "BeadStatusSet", bead: "b1", status: { status: "Building" } }, corr),
    );
    expect(state.warLog.byCorrelation.get(corr)?.map((e) => e.seq)).toEqual([1, 2]);
    expect(state.warLog.entries[0]?.entity).toEqual({ entity: "Goal", id: "g1" });
    expect(state.warLog.entries[1]?.entity).toEqual({ entity: "Bead", id: "b1" });
  });
});

describe("fold — War-Log cold seed (BF-3, idempotent + order-preserving)", () => {
  // A `RecentActivity` cold seed (the recent tail) for the `(project, Fleet)` pair.
  const seed = (...rows: { seq: number; event: EventKind; caused_by?: CorrelationId | null }[]): ServerMessage => ({
    type: "QueryResult",
    data: {
      id: "recent-activity:proj-system",
      kind: {
        query: "RecentActivity",
        items: rows.map((r) => ({ topic: FLEET, seq: r.seq, event: r.event, caused_by: r.caused_by ?? null })),
      },
    },
  });
  const daemonReady: EventKind = { event: "DaemonReady", version: "1" };
  const goalCreated = (goal: string): EventKind => ({
    event: "GoalCreated",
    goal,
    project: P,
    name: goal,
    branch: "b",
    phase: "Plan",
    involve: {} as never,
    planning_seed: null,
  });

  it("cold seed alone seeds the ring, oldest->newest, preserving caused_by", () => {
    const { state } = run(seed({ seq: 1, event: daemonReady }, { seq: 2, event: goalCreated("g1"), caused_by: "corr-1" }));
    expect(state.warLog.entries.map((e) => e.seq)).toEqual([1, 2]);
    expect(state.warLog.byCorrelation.get("corr-1")?.map((e) => e.seq)).toEqual([2]);
  });

  it("live-delta-before-cold-seed -> the older seed merge-inserts ahead (no inversion)", () => {
    // The gateway issues Subscribe + Query concurrently, so a NEWER live delta can land
    // BEFORE the cold seed of OLDER rows. The seed must merge-insert, not blind-append.
    const { state } = run(
      snapshot(FLEET, 4),
      fleet(5, goalCreated("g-live")), // newer live row arrives first
      seed({ seq: 1, event: daemonReady }, { seq: 2, event: goalCreated("g-old") }), // older tail seeds after
    );
    expect(state.warLog.entries.map((e) => e.seq)).toEqual([1, 2, 5]);
  });

  it("cold/live overlap on the same (topic, seq) -> exactly one entry, either order", () => {
    // Seed-then-live.
    const a = run(seed({ seq: 5, event: goalCreated("g") }), snapshot(FLEET, 4), fleet(5, goalCreated("g")));
    expect(a.state.warLog.entries.map((e) => e.seq)).toEqual([5]);
    // Live-then-seed.
    const b = run(snapshot(FLEET, 4), fleet(5, goalCreated("g")), seed({ seq: 5, event: goalCreated("g") }));
    expect(b.state.warLog.entries.map((e) => e.seq)).toEqual([5]);
  });

  it("cold + non-overlapping live -> both present, ordered, no dropped live seam", () => {
    const { state } = run(
      seed({ seq: 1, event: daemonReady }, { seq: 2, event: goalCreated("g1") }),
      snapshot(FLEET, 2),
      fleet(3, goalCreated("g2")),
    );
    expect(state.warLog.entries.map((e) => e.seq)).toEqual([1, 2, 3]);
  });
});

describe("fold — protocol error (N-1, surfaced not swallowed)", () => {
  it("surfaces the latest WireError on the projection", () => {
    const { state } = run({ type: "Error", data: { error: "BadRequest", detail: "nope" } });
    expect(state.lastError).toEqual({ error: "BadRequest", detail: "nope" });
  });

  it("is null until a protocol error arrives", () => {
    const { state } = run(snapshot(FLEET, 0), fleet(1, { event: "DaemonReady", version: "1" }));
    expect(state.lastError).toBeNull();
  });
});

describe("fold — CommandResult (read-your-writes)", () => {
  it("surfaces the synchronous outcome by command id", () => {
    const { state } = run({
      type: "CommandResult",
      data: { id: "c1", outcome: { outcome: "Applied" } },
    });
    expect(state.commandResults.c1).toEqual({ outcome: "Applied" });
  });
});

describe("entityForEvent", () => {
  it("extracts the subject entity per arm; run/daemon events have none", () => {
    expect(entityForEvent({ event: "DaemonReady", version: "1" })).toBeNull();
    expect(entityForEvent({ event: "AgentSpawned", run: "r1", role: "Scout", harness: "Fake" })).toBeNull();
    expect(entityForEvent({ event: "CostUpdated", scope: { entity: "Project", id: "p1" }, spend: { availability: "Unavailable" } })).toEqual({ entity: "Project", id: "p1" });
    expect(entityForEvent({ event: "ProjectConfigResolved", project: "p1", posture: "Supervised" as never })).toEqual({ entity: "Project", id: "p1" });
  });
});
