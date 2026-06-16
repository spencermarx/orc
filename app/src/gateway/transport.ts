// The WebSocket transport seam. A narrow `Transport` interface keeps the fold pure
// and the `Gateway` socket-agnostic; the real `WebSocketTransport` is the only
// product implementation (tested at node level against the real `fake-agent`
// daemon — never a mocked collaborator). The `?token` + origin handshake URL is
// built by `daemonUrlFromLocation` (a native/node client may omit `Origin`).

import type { ClientMessage, ServerMessage } from "@orc/protocol";

/** A bidirectional typed message channel to the daemon. */
export interface Transport {
  /** Register the lifecycle/message handlers and open the channel. */
  open(handlers: TransportHandlers): void;
  send(msg: ClientMessage): void;
  close(): void;
}

export type TransportHandlers = {
  onOpen: () => void;
  onMessage: (msg: ServerMessage) => void;
  onClose: () => void;
};

/** A factory so the `Gateway` can build a fresh socket per (re)connect. */
export type TransportFactory = (url: string) => Transport;

/** The real localhost WebSocket transport. */
export class WebSocketTransport implements Transport {
  #ws: WebSocket | null = null;
  readonly #url: string;

  constructor(url: string) {
    this.#url = url;
  }

  open(handlers: TransportHandlers): void {
    const ws = new WebSocket(this.#url);
    this.#ws = ws;
    ws.onopen = () => handlers.onOpen();
    ws.onclose = () => handlers.onClose();
    ws.onmessage = (event: MessageEvent) => {
      try {
        handlers.onMessage(JSON.parse(String(event.data)) as ServerMessage);
      } catch {
        // Non-JSON frames are outside the typed contract — ignore.
      }
    };
  }

  send(msg: ClientMessage): void {
    this.#ws?.send(JSON.stringify(msg));
  }

  /** The raw socket — diagnostics/tests only (e.g. simulating an unexpected drop). */
  get socket(): WebSocket | null {
    return this.#ws;
  }

  close(): void {
    const ws = this.#ws;
    if (!ws) return;
    // Detach handlers so a deliberate close doesn't trip the reconnect path.
    ws.onopen = null;
    ws.onclose = null;
    ws.onmessage = null;
    ws.close();
    this.#ws = null;
  }
}

export const webSocketTransportFactory: TransportFactory = (url) => new WebSocketTransport(url);

/** Resolve the daemon WebSocket URL from the page's query params (defaults match `orcd`). */
export function daemonUrlFromLocation(search: string): string {
  const params = new URLSearchParams(search);
  const port = params.get("port") ?? "8787";
  const token = params.get("token") ?? "dev-token";
  return `ws://127.0.0.1:${port}/ws?token=${encodeURIComponent(token)}`;
}
