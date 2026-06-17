// The pure fold reducer: `fold(state, ServerMessage) → { state, outbound }`. No
// socket, no React — unit-testable over synthetic frames. It seeds cache from
// `QueryResult`, folds ordered `Delta.event` per `(project, topic)` with `Seq`
// gap-detection, and surfaces `CommandResult`. The two topics fold by durability:
//
//   • Fleet      — durable/resumable: folded into the run roster + the War-Log; a
//                  gap/`Resync` re-`Subscribe`s from the last cursor (replayed).
//   • AgentStream — ephemeral: a bounded client ring; a gap/`Resync` cannot recover
//                  the missed terminal bytes, so the ring shows an honest
//                  "reconnected" seam — never a false-complete scrollback.
//
// The per-run `AwaitingKind` is folded from `AgentAwaitingInput` (G2) so the
// Domain's `AwaitingChoice` composer arm is reachable. `caused_by` rides each
// War-Log entry as provenance, never a reconciliation contract.

import type {
  AgentRole,
  AwaitingKind,
  ClientMessage,
  CommandOutcome,
  EventKind,
  Harness,
  ProjectId,
  QueryResultKind,
  RunId,
  RunState,
  Seq,
  ServerMessage,
  Topic,
} from "@orc/protocol";

import {
  appendWarLog,
  EMPTY_WAR_LOG,
  entityForEvent,
  type WarLogProjection,
} from "./war-log";

/** Bounded-ring capacities (ephemeral stream chunks; durable war-log entries). */
export const STREAM_RING_CAPACITY = 2000;
export const WAR_LOG_CAPACITY = 1000;

/** The live source for an agent run — the roster identity + the folded `AwaitingKind` (G2). */
export type RunRecord = {
  run: RunId;
  role: AgentRole | null;
  harness: Harness | null;
  runState: RunState;
  /** The latest awaited modality (from `AgentAwaitingInput`); `null` until one lands. */
  awaiting: AwaitingKind | null;
};

/** An ephemeral per-run terminal ring; `reconnected` marks an honest loss-on-reconnect seam. */
export type AgentStreamRing = {
  run: RunId;
  chunks: readonly string[];
  reconnected: boolean;
};

export type FoldState = {
  /** The durable Fleet projection (the run roster the dock composes its `AgentRun` from). */
  runs: Readonly<Record<RunId, RunRecord>>;
  /** The ephemeral AgentStream rings, keyed by run. */
  streams: Readonly<Record<RunId, AgentStreamRing>>;
  warLog: WarLogProjection;
  /** The synchronous read-your-writes surface, by `Command.id`. */
  commandResults: Readonly<Record<string, CommandOutcome>>;
  /** Seeded query results, correlated by `Query.id`. */
  queryResults: Readonly<Record<string, QueryResultKind>>;
  /** The per-`(project, topic)` resume cursor (the last folded seq for that pair). */
  cursors: Readonly<Record<string, Seq>>;
};

export const initialFoldState: FoldState = {
  runs: {},
  streams: {},
  warLog: EMPTY_WAR_LOG,
  commandResults: {},
  queryResults: {},
  cursors: {},
};

export type FoldResult = { state: FoldState; outbound: readonly ClientMessage[] };

/** The per-pair sequence-space key (each `(project, topic)` is its own space). */
export function pairKey(project: ProjectId, topic: Topic): string {
  const t = topic.topic === "Fleet" ? "Fleet" : `AgentStream:${topic.run}`;
  return `${project}\u0000${t}`;
}

const resubscribe = (project: ProjectId, topic: Topic, from: Seq): ClientMessage => ({
  type: "Subscribe",
  data: { project, topic, from },
});

/** Fold one server message forward. Pure — all effects are returned as `outbound`. */
export function fold(state: FoldState, msg: ServerMessage): FoldResult {
  switch (msg.type) {
    case "CommandResult":
      return {
        state: { ...state, commandResults: { ...state.commandResults, [msg.data.id]: msg.data.outcome } },
        outbound: [],
      };
    case "QueryResult":
      return { state: seedQuery(state, msg.data.id, msg.data.kind), outbound: [] };
    case "Snapshot": {
      // Establishes the cursor the deltas continue from (the data seed rides `QueryResult`).
      const key = pairKey(msg.data.project, msg.data.topic);
      return { state: { ...state, cursors: { ...state.cursors, [key]: msg.data.seq } }, outbound: [] };
    }
    case "Delta":
      return foldDelta(state, msg.data);
    case "Resync": {
      // The deployed lag signal: Fleet replays from the cursor; AgentStream shows a seam.
      const { project, topic, from } = msg.data;
      const key = pairKey(project, topic);
      const next: FoldState = { ...state, cursors: { ...state.cursors, [key]: from } };
      if (topic.topic === "Fleet") {
        return { state: next, outbound: [resubscribe(project, topic, from)] };
      }
      return { state: markReconnected(next, topic.run), outbound: [] };
    }
    case "Error":
      // A protocol-level error is surfaced via the connection layer, not the fold.
      return { state, outbound: [] };
    default: {
      const _never: never = msg;
      return { state: _never, outbound: [] };
    }
  }
}

type DeltaData = Extract<ServerMessage, { type: "Delta" }>["data"];

function foldDelta(state: FoldState, delta: DeltaData): FoldResult {
  const { project, topic, seq } = delta;
  const key = pairKey(project, topic);
  const cursor = state.cursors[key];

  // Duplicate / already-folded → idempotent no-op.
  if (cursor !== undefined && seq <= cursor) return { state, outbound: [] };

  const expected = cursor === undefined ? seq : cursor + 1;
  if (seq > expected) {
    // A gap. Fleet re-`Subscribe`s from the last cursor so the daemon replays the
    // missed deltas (never silently absorbed). AgentStream cannot replay — advance
    // past the gap and mark the ephemeral seam.
    if (topic.topic === "Fleet") {
      return { state, outbound: [resubscribe(project, topic, cursor ?? seq)] };
    }
    const seamed = markReconnected(state, topic.run);
    return { state: applyEvent({ ...seamed, cursors: { ...seamed.cursors, [key]: seq } }, delta), outbound: [] };
  }

  // In order (or the first frame on a fresh pair) → fold and advance the cursor.
  return { state: applyEvent({ ...state, cursors: { ...state.cursors, [key]: seq } }, delta), outbound: [] };
}

/** Apply a delta's event to the projection — Fleet → roster + War-Log; AgentStream → ring. */
function applyEvent(state: FoldState, delta: DeltaData): FoldState {
  if (delta.topic.topic === "AgentStream") {
    return foldStreamEvent(state, delta.topic.run, delta.event);
  }
  // Fleet: fold the run roster, then append to the War-Log with its provenance.
  const withRuns = foldFleetEvent(state, delta.event);
  return {
    ...withRuns,
    warLog: appendWarLog(
      withRuns.warLog,
      {
        seq: delta.seq,
        project: delta.project,
        event: delta.event,
        entity: entityForEvent(delta.event),
        causedBy: delta.caused_by,
      },
      WAR_LOG_CAPACITY,
    ),
  };
}

function foldStreamEvent(state: FoldState, run: RunId, event: EventKind): FoldState {
  if (event.event !== "AgentOutput") return state;
  const prev = state.streams[run] ?? { run, chunks: [], reconnected: false };
  // The stream now carries raw terminal `bytes` (valid-UTF-8 by construction) in place of `chunk`;
  // the ANSI parser already expects raw VT bytes, so this is a field rename only.
  const chunks = [...prev.chunks, event.bytes].slice(-STREAM_RING_CAPACITY);
  return { ...state, streams: { ...state.streams, [run]: { ...prev, chunks } } };
}

function markReconnected(state: FoldState, run: RunId): FoldState {
  const prev = state.streams[run] ?? { run, chunks: [], reconnected: false };
  return { ...state, streams: { ...state.streams, [run]: { ...prev, reconnected: true } } };
}

/** Fold the run-relevant Fleet events into the roster (incl. the G2 `AwaitingKind` fold). */
function foldFleetEvent(state: FoldState, event: EventKind): FoldState {
  switch (event.event) {
    case "AgentSpawned":
      return upsertRun(state, event.run, {
        run: event.run,
        role: event.role,
        harness: event.harness,
        runState: "Working",
        awaiting: null,
      });
    case "AgentRunStateChanged":
      return patchRun(state, event.run, (r) => ({ ...r, runState: event.run_state }));
    case "AgentAwaitingInput":
      // G2: fold the latest awaited modality per run. The await now carries the option-bearing
      // `detail`; its discriminant tag is the narrow `AwaitingKind` (the renderable `Menu` options
      // ride `detail` to the Phase-5 Session surface, which consumes them there).
      return patchRun(state, event.run, (r) => ({ ...r, awaiting: event.detail.awaiting }));
    case "AgentRespawned":
      return patchRun(state, event.run, (r) => ({ ...r, runState: "Working", awaiting: null }));
    case "AgentReaped":
      return patchRun(state, event.run, (r) => ({ ...r, runState: "Dead" }));
    default:
      // Every other Fleet event is War-Log-only (entity lifecycle / conditions / cost).
      return state;
  }
}

function upsertRun(state: FoldState, run: RunId, record: RunRecord): FoldState {
  const prev = state.runs[run];
  return { ...state, runs: { ...state.runs, [run]: prev ? { ...prev, ...record } : record } };
}

function patchRun(state: FoldState, run: RunId, patch: (r: RunRecord) => RunRecord): FoldState {
  const prev: RunRecord = state.runs[run] ?? {
    run,
    role: null,
    harness: null,
    runState: "Idle",
    awaiting: null,
  };
  return { ...state, runs: { ...state.runs, [run]: patch(prev) } };
}

/** Seed cache from a `QueryResult`; a `Roster` result also seeds the run roster. */
function seedQuery(state: FoldState, id: string, kind: QueryResultKind): FoldState {
  const queryResults = { ...state.queryResults, [id]: kind };
  if (kind.query !== "Roster") return { ...state, queryResults };
  const runs = { ...state.runs };
  for (const entry of kind.entries) {
    const prev = runs[entry.run];
    runs[entry.run] = {
      run: entry.run,
      role: entry.role,
      harness: entry.harness,
      runState: entry.run_state,
      awaiting: prev?.awaiting ?? null,
    };
  }
  return { ...state, queryResults, runs };
}
