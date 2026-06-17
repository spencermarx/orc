// @vitest-environment jsdom
//
// The R9 resilience RTL + axe pass. Three guarantees:
//   1. The daemon-liveness render map is EXHAUSTIVE and honest over `ConnectionStatus`
//      - Connecting (no alarm) -> Connected (full, nub) -> Reconnecting (non-blocking
//      banner, no nub) -> Disconnected (degraded overlay, dock disabled). "Reliability
//      is the product": the operator always knows the daemon's liveness.
//   2. A render throw is CONTAINED to its region (a recoverable error surface) while
//      the surrounding chrome survives, and the region heals on retry.
//   3. A `Rejected{reason}` command surfaces as a toast (no optimistic rollback).

import { act } from "react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "jest-axe";

import { ErrorBoundary } from "../view";
import { installMatchMedia, renderLiveShell } from "./__fixtures__/render-app";

beforeEach(() => installMatchMedia(true));
afterEach(cleanup);

describe("R9 - the degraded-shell render map per ConnectionStatus", () => {
  it("Connecting -> no alarm; Connected -> nub; Reconnecting -> banner; Disconnected -> overlay + disabled dock", async () => {
    const app = renderLiveShell(["/"]);
    await waitFor(() => expect(screen.getByTestId("main-hub")).toBeTruthy());

    // Connecting - neutral loading, no alarm (first connect, not a loss).
    act(() => app.gateway.connect());
    expect(screen.getByTestId("status").textContent).toBe("connecting");
    expect(screen.queryByTestId("reconnect-banner")).toBeNull();
    expect(screen.queryByTestId("disconnected-overlay")).toBeNull();

    // Connected - full live; the live nub is present (it pulses).
    act(() => app.transport.open());
    expect(screen.getByTestId("status").textContent).toBe("connected");
    expect(screen.getByRole("img", { name: "daemon live" })).toBeTruthy();
    expect(screen.queryByTestId("reconnect-banner")).toBeNull();

    // Reconnecting - a NON-BLOCKING banner; the nub halts (no live pulse); navigable.
    act(() => app.transport.close());
    expect(screen.getByTestId("status").textContent).toBe("reconnecting");
    expect(screen.getByTestId("reconnect-banner")).toBeTruthy();
    expect(screen.queryByRole("img", { name: "daemon live" })).toBeNull();
    expect(screen.queryByTestId("disconnected-overlay")).toBeNull();

    // Disconnected - the degraded overlay; the dock is disabled (visible, not hidden).
    act(() => app.gateway.disconnect());
    expect(screen.getByTestId("status").textContent).toBe("disconnected");
    expect(screen.getByTestId("disconnected-overlay")).toBeTruthy();
    const dock = screen.getByRole("region", { name: "Dock" });
    expect(dock.querySelector("fieldset")?.disabled).toBe(true);
  });

  it("the Disconnected degraded shell has no accessibility violations", async () => {
    const app = renderLiveShell(["/"]);
    await waitFor(() => expect(screen.getByTestId("main-hub")).toBeTruthy());
    act(() => app.gateway.connect());
    act(() => app.transport.open());
    act(() => app.gateway.disconnect());
    expect(await axe(document.body)).toHaveNoViolations();
  });
});

describe("R9 - the Rejected-toast surfaces a rejection (no optimistic rollback)", () => {
  it("a Rejected{reason} CommandResult becomes a toast", async () => {
    const app = renderLiveShell(["/"]);
    await waitFor(() => expect(screen.getByTestId("main-hub")).toBeTruthy());
    act(() => app.gateway.connect());
    act(() => app.transport.open());

    expect(screen.queryByTestId("toast")).toBeNull();
    act(() =>
      app.transport.message({
        type: "CommandResult",
        data: { id: "cmd-1", outcome: { outcome: "Rejected", reason: "Goal is paused" } },
      }),
    );
    const toast = await screen.findByTestId("toast");
    expect(toast.textContent).toContain("Goal is paused");
  });

  it("an Applied CommandResult is silent (no toast)", async () => {
    const app = renderLiveShell(["/"]);
    await waitFor(() => expect(screen.getByTestId("main-hub")).toBeTruthy());
    act(() => app.gateway.connect());
    act(() => app.transport.open());
    act(() =>
      app.transport.message({
        type: "CommandResult",
        data: { id: "cmd-ok", outcome: { outcome: "Applied" } },
      }),
    );
    expect(screen.queryByTestId("toast")).toBeNull();
  });
});

/** A component that throws on render until told to recover (the boundary's input). */
function Thrower({ crash }: { crash: boolean }) {
  if (crash) throw new Error("boom");
  return <div data-testid="recovered-region">recovered</div>;
}

describe("R9 - error boundaries isolate a region and recover", () => {
  it("a render throw shows a recoverable surface; the sibling chrome survives; retry heals", async () => {
    let crash = true;
    function Harness() {
      return (
        <div>
          <nav aria-label="chrome">sidebar lives outside the boundary</nav>
          <ErrorBoundary regionLabel="The view">
            <Thrower crash={crash} />
          </ErrorBoundary>
        </div>
      );
    }
    const { rerender } = render(<Harness />);

    // The throw is contained: an error surface renders; the sibling chrome survives.
    expect(screen.getByTestId("error-surface")).toBeTruthy();
    expect(screen.getByRole("navigation", { name: "chrome" })).toBeTruthy();
    expect(screen.queryByTestId("recovered-region")).toBeNull();

    // Fix the cause, then retry -> the region heals (the boundary resets and re-renders).
    crash = false;
    rerender(<Harness />);
    await act(async () => {
      await userEvent.click(screen.getByRole("button", { name: /Try again/ }));
    });
    expect(screen.getByTestId("recovered-region")).toBeTruthy();
    expect(screen.queryByTestId("error-surface")).toBeNull();
  });
});
