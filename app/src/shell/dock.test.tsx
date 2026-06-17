// @vitest-environment jsdom
//
// The live-Dock RTL pass - driving the gateway over the controllable transport. It
// proves the two chains the R10 **wall-clock** browser lane cannot drive against the
// current daemon (BF-5: 15-min hardcoded stall policy; BF-6: a fleet run raises no
// routing-Inbox condition) but which the FRONTEND folds + renders deterministically:
//
//   • AgentRun **Stalled -> respawn**: a `Roster` seed resolves the AgentRun dock, then
//     `AgentRunStateChanged{Stalled}` -> the Composer's Stalled arm; `AgentRespawned` ->
//     back to the live (working) arm.
//   • OrchestratorSurface **Inbox appear -> auto-clear**: an `Inbox` QueryResult lights
//     the "Needs you" rollup + a row; a cleared `Inbox` result decrements it to zero.

import { act } from "react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { cleanup, screen, waitFor, within } from "@testing-library/react";

import type { EntityRef, EventKind, ServerMessage } from "@orc/protocol";

import { installMatchMedia, renderLiveShell, type RenderedLiveShell } from "./__fixtures__/render-app";

beforeEach(() => installMatchMedia(true));
afterEach(cleanup);

/** Bring the live shell to Connected so the dock is enabled. */
function connect(app: RenderedLiveShell): void {
  act(() => app.gateway.connect());
  act(() => app.transport.open());
}

const BEAD_B: EntityRef = { entity: "Bead", id: "B" };

const rosterSeed = (runState: "Working" | "Stalled"): ServerMessage => ({
  type: "QueryResult",
  data: {
    id: "roster-G",
    kind: {
      query: "Roster",
      entries: [{ run: "run-1", role: "Engineer", inhabits: BEAD_B, run_state: runState, harness: "Fake" }],
    },
  },
});

const fleetDelta = (seq: number, event: EventKind): ServerMessage => ({
  type: "Delta",
  data: { project: "P", topic: { topic: "Fleet" }, seq, event, caused_by: null },
});

describe("the live Dock - AgentRun Stalled -> respawn (frontend fold)", () => {
  it("a Roster-resolved AgentRun dock folds Stalled then respawn", async () => {
    const app = renderLiveShell(["/p/P/g/G/b/B"]);
    await waitFor(() => expect(screen.getByTestId("main-session")).toBeTruthy());
    connect(app);

    // Seed the goal roster -> the dock resolves the AgentRun arm (the Composer mounts).
    act(() => app.transport.message(rosterSeed("Working")));
    const dock = await screen.findByRole("region", { name: "Dock" });
    await waitFor(() => expect(within(dock).getByText("working")).toBeTruthy());

    // Stalled -> the Composer's Stalled arm (auto-respawning), Stop still available.
    act(() => app.transport.message(fleetDelta(1, { event: "AgentRunStateChanged", run: "run-1", run_state: "Stalled" })));
    await waitFor(() => expect(within(dock).getByText(/Stalled/)).toBeTruthy());

    // Respawn -> back to the live arm (the quiet respawn seam - runState -> Working).
    act(() => app.transport.message(fleetDelta(2, { event: "AgentRespawned", run: "run-1" })));
    await waitFor(() => expect(within(dock).getByText("working")).toBeTruthy());
    expect(within(dock).queryByText(/Stalled/)).toBeNull();
  });
});

describe("the live Dock - OrchestratorSurface Inbox appear -> auto-clear (frontend fold)", () => {
  const inboxResult = (open: boolean): ServerMessage => ({
    type: "QueryResult",
    data: {
      id: "inbox-proj-system",
      kind: open
        ? {
            query: "Inbox",
            items: [
              {
                condition: { id: "c1", kind: "Question", on: BEAD_B, detail: "Which parser?", cause: null },
                needs_you: true,
                on: BEAD_B,
              },
            ],
            needs_you: 1,
          }
        : { query: "Inbox", items: [], needs_you: 0 },
    },
  });

  it("an Inbox condition lights the Needs-you rollup, then auto-clears", async () => {
    const app = renderLiveShell(["/"]);
    await waitFor(() => expect(screen.getByTestId("main-hub")).toBeTruthy());
    connect(app);

    const dock = screen.getByRole("region", { name: "Dock" });
    const inbox = within(dock).getByRole("region", { name: "Inbox" });
    // Cold: nothing needs you (honest empty).
    expect(within(inbox).getByText(/0 needs you/)).toBeTruthy();

    // Appear: the condition lights the rollup + a row.
    act(() => app.transport.message(inboxResult(true)));
    await waitFor(() => expect(within(inbox).getByText(/1 needs you/)).toBeTruthy());
    expect(within(inbox).getByText("Which parser?")).toBeTruthy();

    // Auto-clear: the resolved Inbox result decrements it back to zero.
    act(() => app.transport.message(inboxResult(false)));
    await waitFor(() => expect(within(inbox).getByText(/0 needs you/)).toBeTruthy());
    expect(within(inbox).queryByText("Which parser?")).toBeNull();
  });
});
