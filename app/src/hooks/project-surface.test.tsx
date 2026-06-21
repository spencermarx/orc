// @vitest-environment jsdom
//
// The Project §13 view-model hooks over a **real `Gateway` driven by a fake transport**
// (drive the real gateway through subscribe/getSnapshot — never mock its internals).
// Covers: the per-goal card VM assembly (status / footer / activity), the gateway
// auto-issuing the BF-3 RecentActivity seed on a Fleet subscribe, and the §28 gate —
// a stalled run lights NO project-level "stalled" figure (run state stays at its native
// altitude: a per-goal live count, never a project/workspace stalled rollup).

import { type ReactNode } from "react";
import { act, render, renderHook, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { ClientMessage, GoalView, ProjectId, ServerMessage } from "@orc/protocol";
import { Gateway } from "../gateway";
import type { Transport, TransportFactory, TransportHandlers } from "../gateway";
import { GoalCard } from "../view";
import { GatewayProvider } from "./gateway-context";
import { ShellStore, ShellStoreProvider } from "./shell-store";
import { useGoalCard } from "./use-goal-card";
import { useGoals } from "./use-goals";
import { useProtocolErrorToasts } from "./use-protocol-error-toasts";

const P: ProjectId = "proj-1";

class FakeTransport implements Transport {
  handlers: TransportHandlers | null = null;
  readonly sent: ClientMessage[] = [];
  closed = false;
  open(handlers: TransportHandlers): void {
    this.handlers = handlers;
  }
  send(msg: ClientMessage): void {
    this.sent.push(msg);
  }
  close(): void {
    this.closed = true;
  }
}

function connectedGateway() {
  const transports: FakeTransport[] = [];
  const factory: TransportFactory = () => {
    const t = new FakeTransport();
    transports.push(t);
    return t;
  };
  const gateway = new Gateway("ws://test", { transportFactory: factory });
  act(() => {
    gateway.connect();
    transports[transports.length - 1]!.handlers?.onOpen();
  });
  const latest = () => transports[transports.length - 1]!;
  const wrapper = ({ children }: { children: ReactNode }) => (
    <GatewayProvider gateway={gateway}>{children}</GatewayProvider>
  );
  const push = (msg: ServerMessage) => act(() => latest().handlers?.onMessage(msg));
  return { gateway, wrapper, push, latest };
}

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

const qr = (id: string, kind: Extract<ServerMessage, { type: "QueryResult" }>["data"]["kind"]): ServerMessage => ({
  type: "QueryResult",
  data: { id, kind },
});

const G = goal();

/** Seed the per-goal slots a card composes from (a STALLED run on `r1` inhabiting `b1`). */
function seedGoalCard(push: (m: ServerMessage) => void) {
  push(qr("beads:g1", { query: "Beads", beads: [beadRow()] }));
  push(
    qr("roster:g1", {
      query: "Roster",
      entries: [
        { run: "r1", role: "Engineer", inhabits: { entity: "Bead", id: "b1" }, run_state: "Stalled", harness: "Fake" },
      ],
    }),
  );
  push(qr("cost:Goal:g1", { query: "Cost", rollup: { scope: { entity: "Goal", id: "g1" }, figure: { availability: "Known", cost_usd: 5, tokens: 84_000n }, cap: null, alert_threshold: null } }));
}

const beadRow = () => ({
  id: "b1" as const,
  goal: "g1" as const,
  project: P,
  title: "parse",
  description: "",
  acceptance_criteria: "",
  status: { status: "Building" as const },
  assignee: "r1" as const,
  provision: null,
  merged: false,
  created_at: 0n,
  merge: null,
});

describe("useGoals — the surface-state union (SF-2)", () => {
  it("issues the BF-3 RecentActivity seed on the (project, Fleet) subscribe", () => {
    const { wrapper, latest } = connectedGateway();
    renderHook(() => useGoals(P), { wrapper });
    const queries = latest().sent.filter((m) => m.type === "Query");
    expect(queries.some((m) => m.type === "Query" && m.data.kind.query === "RecentActivity")).toBe(true);
  });

  it("is loading until the Goals slot lands, then empty / ready", () => {
    const { wrapper, push } = connectedGateway();
    const { result } = renderHook(() => useGoals(P), { wrapper });
    expect(result.current.kind).toBe("loading");

    push(qr("goals:proj-1", { query: "Goals", goals: [] }));
    expect(result.current.kind).toBe("empty");

    push(qr("goals:proj-1", { query: "Goals", goals: [G] }));
    expect(result.current.kind).toBe("ready");
    expect(result.current.kind === "ready" && result.current.goals.map((g) => g.id)).toEqual(["g1"]);
  });
});

describe("useGoalCard — the per-goal VM (M2/M3)", () => {
  it("assembles the per-goal status + footer from its own slots", () => {
    const { wrapper, push } = connectedGateway();
    const { result } = renderHook(() => useGoalCard(G, []), { wrapper });
    seedGoalCard(push);

    const card = result.current;
    expect(card.status.label).toBe("Building");
    expect(card.footer.beads).toBe(1);
    // The stalled run is "live" at its NATIVE altitude (non-Dead), not a project rollup.
    expect(card.footer.live).toBe(1);
    expect(card.footer.cost.label).toBe("$5.00 · 84k tok");
  });
});

describe("useProtocolErrorToasts — protocol error surfaced, not swallowed (N-1)", () => {
  it("pushes a toast for a WireError (once), at the connection layer", () => {
    const { gateway, push } = connectedGateway();
    const store = new ShellStore();
    const wrapper = ({ children }: { children: ReactNode }) => (
      <GatewayProvider gateway={gateway}>
        <ShellStoreProvider store={store}>{children}</ShellStoreProvider>
      </GatewayProvider>
    );
    renderHook(() => useProtocolErrorToasts(), { wrapper });
    expect(store.getSnapshot().toasts).toHaveLength(0);

    push({ type: "Error", data: { error: "BadRequest", detail: "boom" } });
    const toasts = store.getSnapshot().toasts;
    expect(toasts).toHaveLength(1);
    expect(toasts[0]?.tone).toBe("error");
    expect(toasts[0]?.message).toContain("boom");
  });
});

describe("§28 — a stalled run lights no project-level 'stalled' figure", () => {
  it("derives no project/workspace stalled count; the surface shows no 'stalled' figure", () => {
    const { wrapper, push } = connectedGateway();
    const { result } = renderHook(() => useGoalCard(G, []), { wrapper });
    seedGoalCard(push);

    // The VM exposes only native-altitude per-goal data — the goal's own state never
    // resolves to "Stalled" (`goalStatusFrom` maps to Building/Reviewing/Blocked/Paused).
    const card = result.current;
    expect(card.status.label).not.toBe("Stalled");

    // Rendered, the card shows the goal's state — never a "stalled" project figure.
    render(<GoalCard {...card} />);
    expect(screen.queryByText(/stalled/i)).toBeNull();
  });
});
