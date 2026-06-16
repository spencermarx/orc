// @vitest-environment jsdom
//
// The hooks bridge over a **real `Gateway` driven by a fake transport** (the change-2
// fold-test approach — drive the real gateway through subscribe/getSnapshot, never
// mock its internals). Covers: connection status, tail-only stream re-parse with
// stable ids, the reconnect seam, `useCommand` surfacing `Rejected`, selector
// stability (no render storm on an unrelated delta), and ref-counted `useTopic`
// across a Strict-Mode double-mount.

import { StrictMode, type ReactNode } from "react";
import { act, render, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { ClientMessage, ProjectId, RunId, ServerMessage, Topic } from "@orc/protocol";
import { Gateway, type GatewayOptions } from "../gateway";
import type { Transport, TransportFactory, TransportHandlers } from "../gateway";
import { GatewayProvider } from "./gateway-context";
import { useAgentStream } from "./use-agent-stream";
import { useCommand, useCommandResult } from "./use-command";
import { useConnection } from "./use-connection";
import { useTopic } from "./use-topic";

const P: ProjectId = "proj-system";

// ── A controllable fake transport (a real collaborator's seam, not a mock of the
// gateway). The gateway builds one per (re)connect; the controller drives lifecycle. ─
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

function fakeTransport(): { factory: TransportFactory; latest: () => FakeTransport } {
  const transports: FakeTransport[] = [];
  return {
    factory: () => {
      const t = new FakeTransport();
      transports.push(t);
      return t;
    },
    latest: () => transports[transports.length - 1] as FakeTransport,
  };
}

/** A connected gateway + a provider wrapper around it. */
function connectedGateway(options?: GatewayOptions) {
  const { factory, latest } = fakeTransport();
  const gateway = new Gateway("ws://test", { transportFactory: factory, ...options });
  act(() => {
    gateway.connect();
    latest().handlers?.onOpen();
  });
  const wrapper = ({ children }: { children: ReactNode }) => (
    <GatewayProvider gateway={gateway}>{children}</GatewayProvider>
  );
  const push = (msg: ServerMessage) => act(() => latest().handlers?.onMessage(msg));
  return { gateway, wrapper, push, latest };
}

const outputDelta = (run: RunId, seq: number, chunk: string): ServerMessage => ({
  type: "Delta",
  data: { project: P, topic: { topic: "AgentStream", run }, seq, event: { event: "AgentOutput", run, chunk }, caused_by: null },
});

describe("useConnection", () => {
  it("reflects the typed connection status off the snapshot", () => {
    const { wrapper } = connectedGateway();
    const { result } = renderHook(() => useConnection(), { wrapper });
    expect(result.current).toBe("Connected");
  });
});

describe("useAgentStream — incremental tail parse + stable ids", () => {
  it("parses appended chunks tail-only, keeping prior line objects stable", () => {
    const { wrapper, push } = connectedGateway();
    const { result } = renderHook(() => useAgentStream("r1"), { wrapper });

    push(outputDelta("r1", 1, "one\n"));
    push(outputDelta("r1", 2, "two\n"));
    expect(result.current.lines.map((l) => l.id)).toEqual(["L0", "L1"]);
    const firstLineBefore = result.current.lines[0];

    push(outputDelta("r1", 3, "three\n"));
    expect(result.current.lines.map((l) => l.id)).toEqual(["L0", "L1", "L2"]);
    // The prior line object is reused (the tail parse did not re-build it).
    expect(result.current.lines[0]).toBe(firstLineBefore);
  });

  it("surfaces the honest reconnect seam (a stream gap), not a fabricated scrollback", () => {
    const { wrapper, push } = connectedGateway();
    const { result } = renderHook(() => useAgentStream("r1"), { wrapper });
    push(outputDelta("r1", 1, "before gap\n"));
    // A gap (seq 1 → 3) on the ephemeral AgentStream marks the seam in the fold.
    push(outputDelta("r1", 3, "after gap\n"));
    expect(result.current.reconnected).toBe(true);
  });
});

describe("useCommand — read-your-writes, no optimistic layer", () => {
  it("surfaces Rejected{reason} as an inline error; the key correlates the result", () => {
    const { wrapper, push } = connectedGateway();
    const { result } = renderHook(
      () => {
        const command = useCommand();
        return command;
      },
      { wrapper },
    );

    let key = "";
    act(() => {
      key = result.current.send({ family: "AgentControl", command: "Ping", nonce: "x" });
    });

    const { result: outcome } = renderHook(() => useCommandResult(key), { wrapper });
    expect(outcome.current).toBeNull(); // silent until the daemon answers

    push({ type: "CommandResult", data: { id: key, outcome: { outcome: "Rejected", reason: "stale" } } });
    expect(outcome.current).toEqual({ kind: "Error", reason: "stale", treatment: "status-blocked" });
  });

  it("is silent on Applied (nothing to render, nothing to roll back)", () => {
    const { wrapper, push } = connectedGateway();
    const { result } = renderHook(() => useCommand(), { wrapper });
    let key = "";
    act(() => {
      key = result.current.send({ family: "AgentControl", command: "Ping", nonce: "y" });
    });
    const { result: outcome } = renderHook(() => useCommandResult(key), { wrapper });
    push({ type: "CommandResult", data: { id: key, outcome: { outcome: "Applied" } } });
    expect(outcome.current).toEqual({ kind: "Silent" });
  });
});

describe("useProjection — selector stability (no render storm)", () => {
  it("does not re-render a connection consumer when an unrelated stream delta lands", () => {
    const { wrapper, push } = connectedGateway();
    let renders = 0;
    function Probe() {
      useConnection();
      renders += 1;
      return null;
    }
    render(<Probe />, { wrapper });
    const baseline = renders;

    push(outputDelta("r9", 1, "unrelated\n"));
    push(outputDelta("r9", 2, "more\n"));
    // The connection slice is unchanged → the cached reference is returned → no re-render.
    expect(renders).toBe(baseline);
  });
});

describe("useTopic — ref-counted, Strict-Mode double-mount safe", () => {
  it("subscribes once for two consumers and unsubscribes only when the last unmounts", () => {
    const { wrapper, latest } = connectedGateway();
    const fleet: Topic = { topic: "Fleet" };
    const a = renderHook(() => useTopic(P, fleet), { wrapper });
    const b = renderHook(() => useTopic(P, fleet), { wrapper });

    const subscribes = () => latest().sent.filter((m) => m.type === "Subscribe").length;
    const unsubscribes = () => latest().sent.filter((m) => m.type === "Unsubscribe").length;

    // One active pair (ref-counted) → exactly one Subscribe, no Unsubscribe yet.
    expect(subscribes()).toBe(1);
    expect(unsubscribes()).toBe(0);

    a.unmount();
    expect(unsubscribes()).toBe(0); // still one consumer holds the pair
    b.unmount();
    expect(unsubscribes()).toBe(1); // the last consumer released it
  });

  it("survives a Strict-Mode double-mount with a balanced ref-count", () => {
    const { gateway, latest } = connectedGateway();
    const wrapper = ({ children }: { children: ReactNode }) => (
      <StrictMode>
        <GatewayProvider gateway={gateway}>{children}</GatewayProvider>
      </StrictMode>
    );
    const fleet: Topic = { topic: "Fleet" };
    const { unmount } = renderHook(() => useTopic(P, fleet), { wrapper });

    // After the double-invoke (subscribe → unsubscribe → subscribe) the pair is live.
    const subs = latest().sent.filter((m) => m.type === "Subscribe").length;
    const unsubs = latest().sent.filter((m) => m.type === "Unsubscribe").length;
    expect(subs - unsubs).toBe(1);

    unmount();
    const subs2 = latest().sent.filter((m) => m.type === "Subscribe").length;
    const unsubs2 = latest().sent.filter((m) => m.type === "Unsubscribe").length;
    expect(subs2 - unsubs2).toBe(0); // fully released
  });
});
