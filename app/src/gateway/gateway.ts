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
import type { WarLogProjection } from "./war-log";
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
};

type Listener = () => void;

type ActiveSub = { project: ProjectId; topic: Topic; seed: Query | null; refs: number };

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
  subscribeTopic(project: ProjectId, topic: Topic, seed: Query | null = null): () => void {
    const key = pairKey(project, topic);
    const existing = this.#subs.get(key);
    if (existing) {
      existing.refs += 1;
    } else {
      const sub: ActiveSub = { project, topic, seed, refs: 1 };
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
    // Gateway owns query-issuance: send the seed and let the fold correlate `QueryResult` by id.
    if (sub.seed) this.#rawSend({ type: "Query", data: sub.seed });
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
    };
  }
}
