// The data-access / anti-corruption gateway: the only place that touches the raw WebSocket and the
// wire `@orc/protocol` types. Everything above it works in domain terms.

import type { ClientMessage, ServerMessage } from "@orc/protocol";

export type ConnectionStatus = "connecting" | "connected" | "closed";

/** A thin typed client over the daemon's localhost WebSocket. */
export class DaemonClient {
  readonly ws: WebSocket;

  constructor(url: string) {
    this.ws = new WebSocket(url);
  }

  onOpen(handler: () => void): this {
    this.ws.onopen = () => handler();
    return this;
  }

  onMessage(handler: (msg: ServerMessage) => void): this {
    this.ws.onmessage = (event: MessageEvent<string>) => {
      try {
        handler(JSON.parse(event.data) as ServerMessage);
      } catch {
        // Ignore non-JSON frames; the contract guarantees JSON envelopes.
      }
    };
    return this;
  }

  onClose(handler: () => void): this {
    this.ws.onclose = () => handler();
    return this;
  }

  send(msg: ClientMessage): void {
    this.ws.send(JSON.stringify(msg));
  }

  close(): void {
    this.ws.close();
  }
}

/** Resolve the daemon WebSocket URL from the page's query params (defaults match `orcd`). */
export function daemonUrlFromLocation(search: string): string {
  const params = new URLSearchParams(search);
  const port = params.get("port") ?? "8787";
  const token = params.get("token") ?? "dev-token";
  return `ws://127.0.0.1:${port}/ws?token=${encodeURIComponent(token)}`;
}
