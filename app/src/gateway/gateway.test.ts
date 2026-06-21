// The `Gateway` standing-query lifecycle — driven through a fake transport (a real
// collaborator's seam, not a mock of the gateway). Covers SF-6 (the disposed slot is
// evicted so a re-subscribe reads fresh, never stale) and SF-7 (every standing query is
// re-issued on reconnect — the per-goal fan-out survives a drop with none dropped).

import { describe, expect, it } from "vitest";

import type { ClientMessage, ServerMessage } from "@orc/protocol";
import { Gateway } from "./gateway";
import type { Transport, TransportFactory, TransportHandlers } from "./transport";

class FakeTransport implements Transport {
  handlers: TransportHandlers | null = null;
  readonly sent: ClientMessage[] = [];
  open(handlers: TransportHandlers): void {
    this.handlers = handlers;
  }
  send(msg: ClientMessage): void {
    this.sent.push(msg);
  }
  close(): void {
    // A deliberate close from the gateway; the harness drives `onClose` explicitly.
  }
}

function harness() {
  const transports: FakeTransport[] = [];
  const factory: TransportFactory = () => {
    const t = new FakeTransport();
    transports.push(t);
    return t;
  };
  const gw = new Gateway("ws://test", { transportFactory: factory, reconnectDelayMs: 0 });
  const latest = () => transports[transports.length - 1]!;
  gw.connect();
  latest().handlers!.onOpen();
  return { gw, latest };
}

const costQuery = (goalId: string) => ({
  id: `cost:Goal:${goalId}`,
  kind: { query: "Cost", scope: { entity: "Goal", id: goalId } } as const,
});

const costResult = (goalId: string, usd: number): ServerMessage => ({
  type: "QueryResult",
  data: {
    id: `cost:Goal:${goalId}`,
    kind: { query: "Cost", rollup: { scope: { entity: "Goal", id: goalId }, figure: { availability: "Known", cost_usd: usd, tokens: 0n }, cap: null, alert_threshold: null } },
  },
});

const queryIds = (t: FakeTransport): string[] =>
  t.sent.filter((m): m is Extract<ClientMessage, { type: "Query" }> => m.type === "Query").map((m) => m.data.id);

describe("Gateway.query — SF-6 slot eviction on disposal", () => {
  it("evicts the cached slot on last disposal so a re-subscribe reads fresh, not stale", () => {
    const { gw, latest } = harness();
    const dispose = gw.query(costQuery("g1"));
    latest().handlers!.onMessage(costResult("g1", 5));
    expect(gw.getSnapshot().queryResults["cost:Goal:g1"]).toBeDefined();

    dispose();
    // The slot is gone — not a lingering stale read.
    expect(gw.getSnapshot().queryResults["cost:Goal:g1"]).toBeUndefined();

    // Re-subscribe: until the fresh result lands, the read is empty (never the old $5).
    gw.query(costQuery("g1"));
    expect(gw.getSnapshot().queryResults["cost:Goal:g1"]).toBeUndefined();
    latest().handlers!.onMessage(costResult("g1", 9));
    const slot = gw.getSnapshot().queryResults["cost:Goal:g1"];
    expect(slot?.query === "Cost" && slot.rollup.figure.availability === "Known" && slot.rollup.figure.cost_usd).toBe(9);
  });

  it("keeps the slot while another consumer still holds the query", () => {
    const { gw, latest } = harness();
    const a = gw.query(costQuery("g1"));
    gw.query(costQuery("g1")); // second consumer, same id
    latest().handlers!.onMessage(costResult("g1", 5));
    a(); // one disposes; the other still holds it
    expect(gw.getSnapshot().queryResults["cost:Goal:g1"]).toBeDefined();
  });
});

describe("Gateway.query — SF-7 reconnect re-issues every standing query", () => {
  it("re-issues all N standing queries on reconnect — none dropped", async () => {
    const { gw, latest } = harness();
    const N = 25;
    for (let i = 0; i < N; i++) gw.query(costQuery(`g${i}`));
    // All N were issued on the live socket.
    expect(new Set(queryIds(latest())).size).toBe(N);

    // Force an unexpected drop → reconnect (delay 0) → drive the fresh socket open.
    latest().handlers!.onClose();
    await new Promise((r) => setTimeout(r, 1));
    latest().handlers!.onOpen();

    // Every standing query is re-issued on the resumed socket (the per-goal fan-out survives).
    const reissued = new Set(queryIds(latest()));
    for (let i = 0; i < N; i++) expect(reissued.has(`cost:Goal:g${i}`)).toBe(true);
  });
});
