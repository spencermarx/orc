// The `Gateway` — the framework-agnostic observable (`subscribe`/`getSnapshot`, the
// `useSyncExternalStore` shape, **zero React, zero `@tanstack`**). It owns the real
// socket, the multi-`(project, topic)` subscription manager (ref-counted, demuxed),
// reconnect-with-resume, query issuance for the seed, and the typed connection
// status; the change-3 hooks bridge this observable into React via
// `useSyncExternalStore` (TanStack/Zustand were CUT — the gateway already IS the
// store + fan-out + resume; see ADR-019). The fold itself is the pure reducer in
// `fold.ts`.

import type {
  Command,
  CommandOutcome,
  ProjectId,
  Query,
  QueryResultKind,
  ServerMessage,
  Topic,
  WireError,
} from "@orc/protocol";

import type { ConnectionStatus } from "./connection-status";
import {
  fold,
  initialFoldState,
  pairKey,
  type AgentStreamRing,
  type FoldState,
  type RunRecord,
} from "./fold";
import { recentActivityQueryId, WAR_LOG_SEED_LIMIT, type WarLogProjection } from "../domain";
import {
  webSocketTransportFactory,
  type Transport,
  type TransportFactory,
} from "./transport";

/** The folded projection the surfaces read — a plain snapshot, no framework types. */
export type GatewaySnapshot = {
  connection: ConnectionStatus;
  runs: Readonly<Record<string, RunRecord>>;
  streams: Readonly<Record<string, AgentStreamRing>>;
  warLog: WarLogProjection;
  commandResults: Readonly<Record<string, CommandOutcome>>;
  queryResults: Readonly<Record<string, QueryResultKind>>;
  /** The latest protocol-level `WireError` (N-1) — surfaced via the R9 toast, never swallowed. */
  lastError: WireError | null;
};

type Listener = () => void;

type ActiveSub = { project: ProjectId; topic: Topic; refs: number };

export type GatewayOptions = {
  /** Inject a transport factory (defaults to the real WebSocket); reconnect delay in ms. */
  transportFactory?: TransportFactory;
  reconnectDelayMs?: number;
};

export class Gateway {
  readonly #url: string;
  readonly #factory: TransportFactory;
  readonly #reconnectDelayMs: number;

  #transport: Transport | null = null;
  #connection: ConnectionStatus = "Disconnected";
  #state: FoldState = initialFoldState;
  #snapshot: GatewaySnapshot;

  readonly #listeners = new Set<Listener>();
  readonly #subs = new Map<string, ActiveSub>();
  /** Standing point-queries (Goals/GoalHistory/Cost/Beads/Roster), ref-counted by `Query.id`. */
  readonly #queries = new Map<string, { query: Query; refs: number }>();
  /** One-shot client messages buffered until the socket is open (e.g. commands). */
  #pending: Command[] = [];
  #closedByUs = false;
  #reconnectTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(url: string, options: GatewayOptions = {}) {
    this.#url = url;
    this.#factory = options.transportFactory ?? webSocketTransportFactory;
    this.#reconnectDelayMs = options.reconnectDelayMs ?? 300;
    this.#snapshot = this.#build();
  }

  // ── The observable (the `useSyncExternalStore` contract) ─────────────────────
  readonly subscribe = (listener: Listener): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly getSnapshot = (): GatewaySnapshot => this.#snapshot;

  // ── Connection lifecycle ─────────────────────────────────────────────────────
  connect(): void {
    if (this.#connection === "Connected" || this.#connection === "Connecting") return;
    this.#closedByUs = false;
    this.#open("Connecting");
  }

  /** Tear down the socket deliberately (no reconnect). */
  disconnect(): void {
    this.#closedByUs = true;
    if (this.#reconnectTimer) clearTimeout(this.#reconnectTimer);
    this.#reconnectTimer = null;
    this.#transport?.close();
    this.#transport = null;
    this.#setConnection("Disconnected");
  }

  #open(status: ConnectionStatus): void {
    this.#setConnection(status);
    const transport = this.#factory(this.#url);
    this.#transport = transport;
    transport.open({
      onOpen: () => this.#onOpen(),
      onMessage: (msg) => this.#onMessage(msg),
      onClose: () => this.#onClose(),
    });
  }

  #onOpen(): void {
    this.#setConnection("Connected");
    // Re-subscribe every active pair from its in-memory cursor (resume across a drop;
    // a fresh `Gateway` cold-loads from `null`), re-issuing seeds, then flush commands.
    for (const sub of this.#subs.values()) this.#sendSubscribe(sub);
    // Re-issue every standing point-query so its result refreshes after a resume.
    for (const { query } of this.#queries.values()) this.#rawSend({ type: "Query", data: query });
    const pending = this.#pending;
    this.#pending = [];
    for (const command of pending) this.#rawSend({ type: "Command", data: command });
  }

  #onMessage(msg: ServerMessage): void {
    const { state, outbound } = fold(this.#state, msg);
    this.#state = state;
    for (const out of outbound) this.#rawSend(out);
    this.#recompute();
  }

  #onClose(): void {
    this.#transport = null;
    if (this.#closedByUs) {
      this.#setConnection("Disconnected");
      return;
    }
    // An unexpected drop → reconnect, resuming from the in-memory cursors.
    this.#setConnection("Reconnecting");
    this.#reconnectTimer = setTimeout(() => this.#open("Reconnecting"), this.#reconnectDelayMs);
  }

  // ── Subscription manager (ref-counted per `(project, topic)`) ─────────────────
  /** Subscribe a `(project, topic)` pair (ref-counted); returns the unsubscribe. */
  subscribeTopic(project: ProjectId, topic: Topic): () => void {
    const key = pairKey(project, topic);
    const existing = this.#subs.get(key);
    if (existing) {
      existing.refs += 1;
    } else {
      const sub: ActiveSub = { project, topic, refs: 1 };
      this.#subs.set(key, sub);
      if (this.#connection === "Connected") this.#sendSubscribe(sub);
    }
    return () => this.#unsubscribeTopic(key);
  }

  #unsubscribeTopic(key: string): void {
    const sub = this.#subs.get(key);
    if (!sub) return;
    sub.refs -= 1;
    if (sub.refs > 0) return;
    this.#subs.delete(key);
    if (this.#connection === "Connected") {
      this.#rawSend({ type: "Unsubscribe", data: { project: sub.project, topic: sub.topic } });
    }
  }

  #sendSubscribe(sub: ActiveSub): void {
    const from = this.#state.cursors[pairKey(sub.project, sub.topic)] ?? null;
    this.#rawSend({ type: "Subscribe", data: { project: sub.project, topic: sub.topic, from } });
    // BF-3 cold-seed: on a `(project, Fleet)` subscribe the gateway issues
    // `RecentActivity{project, limit}` so the War-Log (and the OrchestratorSurface dock
    // it feeds) is non-empty on cold load. The fold merge-inserts each `ActivityRow`
    // idempotently by `(topic, seq)`, so re-issuing on reconnect-resume is harmless
    // (a row already present from the live stream collapses to one). The id is
    // deterministic per project so a re-issue overwrites the same `queryResults` slot.
    if (sub.topic.topic === "Fleet") {
      this.#rawSend({
        type: "Query",
        data: {
          id: recentActivityQueryId(sub.project),
          kind: { query: "RecentActivity", project: sub.project, limit: WAR_LOG_SEED_LIMIT },
        },
      });
    }
  }

  /**
   * Issue a standing point-query (Goals / GoalHistory / Cost / Beads / Roster) — the
   * non-topic reads the surfaces seed. Ref-counted by `Query.id` (many consumers, one
   * issuance), sent now if connected, and re-issued on reconnect so the result refreshes
   * after a resume. Returns a disposer that drops one ref; on the LAST disposal it also
   * **evicts the cached `queryResults[id]` slot** (SF-6: a standing query is not a
   * session cache — a disposed-then-re-subscribed consumer must get a fresh result, never
   * a stale read from before its own query lands).
   */
  query(query: Query): () => void {
    const existing = this.#queries.get(query.id);
    if (existing) {
      existing.refs += 1;
    } else {
      this.#queries.set(query.id, { query, refs: 1 });
      if (this.#connection === "Connected") this.#rawSend({ type: "Query", data: query });
    }
    return () => {
      const q = this.#queries.get(query.id);
      if (!q) return;
      q.refs -= 1;
      if (q.refs <= 0) {
        this.#queries.delete(query.id);
        this.#evictQuerySlot(query.id);
      }
    };
  }

  /** Drop a disposed query's cached slot so the next subscribe re-reads it fresh (SF-6). */
  #evictQuerySlot(id: string): void {
    if (!(id in this.#state.queryResults)) return;
    // Spread-rest rebuilds the record on each disposal. Deliberately NOT a `Map.delete`
    // (S2-13): at today's scale the record is small and disposals are infrequent; swap to a
    // `Map` only if a real performance signal (a large standing-query set churning) appears.
    const { [id]: _removed, ...rest } = this.#state.queryResults;
    this.#state = { ...this.#state, queryResults: rest };
    this.#recompute();
  }

  /** Issue a command; buffered until the socket is open, then surfaced via `CommandResult`. */
  sendCommand(command: Command): void {
    if (this.#connection === "Connected") {
      this.#rawSend({ type: "Command", data: command });
    } else {
      this.#pending.push(command);
    }
  }

  // ── internals ────────────────────────────────────────────────────────────────
  #rawSend(msg: Parameters<Transport["send"]>[0]): void {
    this.#transport?.send(msg);
  }

  #setConnection(status: ConnectionStatus): void {
    if (this.#connection === status) return;
    this.#connection = status;
    this.#recompute();
  }

  #recompute(): void {
    this.#snapshot = this.#build();
    for (const listener of this.#listeners) listener();
  }

  #build(): GatewaySnapshot {
    return {
      connection: this.#connection,
      runs: this.#state.runs,
      streams: this.#state.streams,
      warLog: this.#state.warLog,
      commandResults: this.#state.commandResults,
      queryResults: this.#state.queryResults,
      lastError: this.#state.lastError,
    };
  }
}
