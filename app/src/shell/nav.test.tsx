// @vitest-environment jsdom
//
// The GOLDEN NAV tests — the router-driven half of the breadcrumb canonical-back-stack
// pins (the pure half is `domain/navigation.test.ts`). These nail the highest-rework-
// risk seam end-to-end through the real router + shell: drill-push, jump-rewrite-to-
// canonical, deep-link-seed, and segment-click-back. The invariant under test: the
// breadcrumb is the canonical ancestor path of the current node; the URL is that
// canonical path; in-app back follows the canonical chain — never raw browser history.

import { act } from "react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import type { NodeLocation } from "../domain";
import { navTargetFor } from "../routes/locations";
import { installMatchMedia, renderApp, type RenderedApp } from "./__fixtures__/render-app";

function breadcrumb(): HTMLElement {
  return screen.getByRole("navigation", { name: "Breadcrumb" });
}

/** The visible breadcrumb segment labels+ids, in order (the canonical path). */
function crumbText(): string {
  return breadcrumb().textContent ?? "";
}

// Drill / jump both navigate to a node's CANONICAL route — exactly how the shell does
// it (`navigate(navTargetFor(location))`). Drilling = a deeper child; jumping = a
// cross-branch node. The breadcrumb re-derives from the resulting route.
async function goto(app: RenderedApp, location: NodeLocation) {
  await act(async () => {
    await app.router.navigate(navTargetFor(location));
  });
}

beforeEach(() => installMatchMedia(true)); // desktop shell for the breadcrumb assertions
afterEach(cleanup);

describe("golden nav — the breadcrumb canonical back-stack", () => {
  it("deep-link-seed: loading a deep URL resolves the full canonical path", async () => {
    renderApp(["/p/X/g/Y/b/Z"]);
    await waitFor(() => expect(screen.getByTestId("main-session")).toBeTruthy());

    const text = crumbText();
    expect(text).toContain("Workspace");
    expect(text).toContain("X");
    expect(text).toContain("Y");
    expect(text).toContain("Z");
    // The current (leaf) segment is inert — not a back button.
    expect(within(breadcrumb()).queryByRole("button", { name: /Bead/ })).toBeNull();
  });

  it("drill-push: drilling to a child pushes one canonical segment + rewrites the URL", async () => {
    const app = renderApp(["/p/X"]);
    await waitFor(() => expect(screen.getByTestId("main-project")).toBeTruthy());
    expect(crumbText()).not.toContain("Y");

    await goto(app, { node: "Goal", projectId: "X", goalId: "Y" });

    await waitFor(() => expect(screen.getByTestId("main-goal")).toBeTruthy());
    expect(app.router.state.location.pathname).toBe("/p/X/g/Y");
    expect(crumbText()).toContain("Y"); // the pushed Goal segment
  });

  it("jump-rewrite-canonical: a cross-branch jump rewrites the breadcrumb to the target's canonical path", async () => {
    const app = renderApp(["/p/X/g/Y"]);
    await waitFor(() => expect(screen.getByTestId("main-goal")).toBeTruthy());

    // Jump into a deep node in a DIFFERENT branch.
    await goto(app, { node: "Bead", projectId: "A", goalId: "B", beadId: "C" });

    await waitFor(() => expect(screen.getByTestId("main-session")).toBeTruthy());
    expect(app.router.state.location.pathname).toBe("/p/A/g/B/b/C");
    const text = crumbText();
    // The breadcrumb is the TARGET's canonical path — no jump-origin (X / Y) survives.
    expect(text).toContain("A");
    expect(text).toContain("B");
    expect(text).toContain("C");
    expect(text).not.toContain("X");
    expect(text).not.toContain("Y");
  });

  it("segment-click-back: clicking an ancestor segment follows the canonical chain (not the jump origin)", async () => {
    const app = renderApp(["/p/X/g/Y"]);
    await waitFor(() => expect(screen.getByTestId("main-goal")).toBeTruthy());

    // Jump to A/B/C, then click the Goal (B) breadcrumb segment.
    await goto(app, { node: "Bead", projectId: "A", goalId: "B", beadId: "C" });
    await waitFor(() => expect(screen.getByTestId("main-session")).toBeTruthy());

    const goalSegment = within(breadcrumb()).getByRole("button", { name: /Goal/ });
    await act(async () => {
      await userEvent.click(goalSegment);
    });

    // Back went to the canonical Goal ancestor (A/B), NOT the jump origin (X/Y).
    await waitFor(() => expect(screen.getByTestId("main-goal")).toBeTruthy());
    expect(app.router.state.location.pathname).toBe("/p/A/g/B");
    expect(crumbText()).not.toContain("X");
  });
});
