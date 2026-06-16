// @vitest-environment jsdom
//
// `useDependencyGraph` over a **real `Gateway` driven by a fake transport** (the change-2
// fold-test approach — never mock the gateway's internals). The load-bearing case is the
// **join-skew contract** (board F5): `Dependencies` and `Beads` fold from two independent
// topics that can arrive out of step. An edge to a not-yet-loaded bead must degrade to a
// neutral placeholder node + a held edge — never a silent drop, an `undefined` status, or
// a NaN coordinate — and resolve cleanly once `Beads` catches up.

import { type ReactNode } from "react";
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type {
  BeadId,
  BeadView,
  ClientMessage,
  DomainStatus,
  GoalId,
  ProjectId,
  ServerMessage,
} from "@orc/protocol";
import { Gateway } from "../gateway";
import type { Transport, TransportFactory, TransportHandlers } from "../gateway";
import { GatewayProvider } from "./gateway-context";
import { useDependencyGraph } from "./use-dependency-graph";

const P: ProjectId = "proj-system";
const G: GoalId = "goal-1";

class FakeTransport implements Transport {
  handlers: TransportHandlers | null = null;
  readonly sent: ClientMessage[] = [];
  open(handlers: TransportHandlers): void {
    this.handlers = handlers;
  }
  send(msg: ClientMessage): void {
    this.sent.push(msg);
  }
  close(): void {}
}

function connectedGateway() {
  const transports: FakeTransport[] = [];
  const factory: TransportFactory = () => {
    const t = new FakeTransport();
    transports.push(t);
    return t;
  };
  const gateway = new Gateway("ws://test", { transportFactory: factory });
  const latest = () => transports[transports.length - 1] as FakeTransport;
  act(() => {
    gateway.connect();
    latest().handlers?.onOpen();
  });
  const wrapper = ({ children }: { children: ReactNode }) => (
    <GatewayProvider gateway={gateway}>{children}</GatewayProvider>
  );
  const push = (msg: ServerMessage) => act(() => latest().handlers?.onMessage(msg));
  return { wrapper, push };
}

function bead(id: string, goal: GoalId = G, status: DomainStatus = { status: "Building" }): BeadView {
  return {
    id,
    goal,
    project: P,
    title: `title-${id}`,
    description: "",
    acceptance_criteria: "",
    status,
    assignee: null,
    provision: null,
    merged: false,
    created_at: 0n,
    merge: null,
  };
}

const beadsResult = (beads: BeadView[]): ServerMessage => ({
  type: "QueryResult",
  data: { id: "beads-1", kind: { query: "Beads", beads } },
});

const depsResult = (edges: ReadonlyArray<{ bead: BeadId; depends_on: BeadId }>): ServerMessage => ({
  type: "QueryResult",
  data: { id: "deps-1", kind: { query: "Dependencies", edges: [...edges] } },
});

describe("useDependencyGraph — join-skew contract (board F5)", () => {
  it("degrades an edge to a not-yet-loaded bead to a placeholder + held edge, then resolves", () => {
    const { wrapper, push } = connectedGateway();
    const { result } = renderHook(() => useDependencyGraph(G), { wrapper });

    // Dependencies arrives FIRST (A→B), and Beads has only A — B is unresolved.
    push(beadsResult([bead("A")]));
    push(depsResult([{ bead: "B", depends_on: "A" }]));

    const skewed = result.current.graph;
    const a = skewed.nodes.find((n) => n.id === "A");
    const b = skewed.nodes.find((n) => n.id === "B");

    // A resolved with its status border; B is a neutral placeholder.
    expect(a?.placeholder).toBe(false);
    expect(a?.state).toBe("Building");
    expect(b?.placeholder).toBe(true);
    expect(b?.borderTreatment).toBe("ink-quaternary");
    expect(b?.state).toBe(""); // never an `undefined` status
    // The edge is HELD until both endpoints resolve — not silently dropped, just not drawn.
    expect(skewed.edges).toHaveLength(0);
    // No NaN coordinate anywhere.
    for (const n of skewed.nodes) {
      expect(Number.isFinite(n.x)).toBe(true);
      expect(Number.isFinite(n.y)).toBe(true);
    }

    // `Beads` catches up (same query id ⇒ replaces) — B resolves, the edge draws.
    push(beadsResult([bead("A"), bead("B", G, { status: "Reviewing", round: 2 })]));

    const resolved = result.current.graph;
    const b2 = resolved.nodes.find((n) => n.id === "B");
    expect(b2?.placeholder).toBe(false);
    expect(b2?.state).toBe("Reviewing · R2");
    expect(resolved.edges).toHaveLength(1);
    expect(resolved.edges[0]?.id).toBe("A->B");
    expect(resolved.edges[0]?.back).toBe(false);
  });

  it("scopes edges to the goal — a cross-goal edge (neither endpoint in this goal) is skipped", () => {
    const { wrapper, push } = connectedGateway();
    const { result } = renderHook(() => useDependencyGraph(G), { wrapper });

    push(beadsResult([bead("A"), bead("X", "goal-other")]));
    // Edge between two OTHER-goal beads — neither endpoint is one of G's beads.
    push(depsResult([{ bead: "X", depends_on: "Y" }]));

    const g = result.current.graph;
    // Only A (this goal) is graphed; the cross-goal edge + its endpoints don't appear.
    expect(g.nodes.map((n) => n.id)).toEqual(["A"]);
    expect(g.edges).toHaveLength(0);
  });
});

describe("useDependencyGraph — the view-model + the selection callback", () => {
  it("positions a small DAG and resolves status borders", () => {
    const { wrapper, push } = connectedGateway();
    const { result } = renderHook(() => useDependencyGraph(G), { wrapper });

    push(beadsResult([bead("A"), bead("B"), bead("C", G, { status: "Done" })]));
    push(depsResult([{ bead: "B", depends_on: "A" }, { bead: "C", depends_on: "B" }]));

    const g = result.current.graph;
    expect(g.nodes.map((n) => n.id)).toEqual(["A", "B", "C"]); // sorted, deterministic
    expect(g.edges.map((e) => e.id)).toEqual(["A->B", "B->C"]);
    expect(g.legend).not.toHaveLength(0);
    // Status borders resolved through the domain map (C is Done).
    expect(g.nodes.find((n) => n.id === "C")?.borderTreatment).toBe("status-done");
  });

  it("forwards onSelectBead to the injected handler (the Phase-5 router jump seam)", () => {
    const onSelect = vi.fn();
    const { wrapper, push } = connectedGateway();
    const { result } = renderHook(() => useDependencyGraph(G, { onSelect }), { wrapper });
    push(beadsResult([bead("A")]));

    act(() => result.current.onSelectBead("A"));
    expect(onSelect).toHaveBeenCalledWith("A");
  });
});
