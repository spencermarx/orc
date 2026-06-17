// @vitest-environment jsdom
//
// The state-continuity pin (ADR-022) — crossing the breakpoint mid-session mounts the
// OTHER shell while preserving the route + breadcrumb back-stack + the shell-store
// state (dock/reach). All of that lives in the shared-core providers ABOVE the shell
// swap, so a matchMedia flip swaps the shell tree with no lost place (and, in 4b, no
// reconnect). Desktop chrome must NOT survive on mobile (mount exactly one shell).

import { act } from "react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { cleanup, screen, waitFor } from "@testing-library/react";

import type { EntityRef, ProjectId } from "@orc/protocol";

import { installMatchMedia, renderApp } from "./__fixtures__/render-app";

let viewport: { set(desktop: boolean): void };

beforeEach(() => {
  viewport = installMatchMedia(true); // start on the desktop shell
});
afterEach(cleanup);

const REACH: EntityRef = { entity: "Project", id: "proj-reach" as ProjectId };

describe("state continuity across the breakpoint", () => {
  it("preserves route + breadcrumb + dock/reach when the viewport crosses the breakpoint", async () => {
    const app = renderApp(["/p/X/g/Y"]);
    await waitFor(() => expect(screen.getByTestId("main-goal")).toBeTruthy());

    // Seed some shell-store state (dock open by default; set a reach target).
    act(() => {
      app.store.dispatch({ type: "setReachTarget", target: REACH });
    });

    // Desktop shell is mounted: the live Dock column region is present.
    expect(screen.getByRole("region", { name: "Dock" })).toBeTruthy();

    // Cross the breakpoint → mobile.
    act(() => {
      viewport.set(false);
    });

    // The OTHER shell mounted: the desktop Dock column is gone; the mobile
    // conversation-bar is present (the dock-open state was respected, not reset).
    await waitFor(() => expect(screen.getByRole("region", { name: "Conversation" })).toBeTruthy());
    expect(screen.queryByRole("region", { name: "Dock" })).toBeNull();

    // Route preserved (no lost place), breadcrumb preserved (still the Goal canonical path).
    expect(app.router.state.location.pathname).toBe("/p/X/g/Y");
    expect(screen.getByRole("navigation", { name: "Breadcrumb" }).textContent).toContain("Y");

    // Shell-store state preserved across the shell swap (same store above the swap).
    expect(app.store.getSnapshot().reachTarget).toEqual(REACH);
    expect(app.store.getSnapshot().dockOpen).toBe(true);

    // And back to desktop — the desktop shell remounts with the same place + state.
    act(() => {
      viewport.set(true);
    });
    await waitFor(() => expect(screen.getByRole("region", { name: "Dock" })).toBeTruthy());
    expect(app.router.state.location.pathname).toBe("/p/X/g/Y");
    expect(app.store.getSnapshot().reachTarget).toEqual(REACH);
  });
});
