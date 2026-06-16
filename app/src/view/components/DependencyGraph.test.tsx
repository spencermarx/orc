// @vitest-environment jsdom
//
// `<DependencyGraph>` is props-only: given a positioned VM it draws the SVG (neutral-seam
// bezier edges, status-bordered foreignObject node cards, dashed back-edges) + a real-DOM
// legend — no layout compute, no gateway/hook import. Focusable nodes activate
// `onSelectBead` by click AND keyboard (a native `<button>`); placeholders are inert.

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { buildDependencyGraphVM } from "../../hooks";
import type { QueryResults } from "../../domain";
import { DependencyGraph } from "./DependencyGraph";
import { DIAMOND_VM, EMPTY_VM, LINEAR_VM } from "./__fixtures__/dag-fixtures";

describe("DependencyGraph — the props-only SVG render", () => {
  it("renders one focusable node button per resolved bead and the seam edges", () => {
    render(<DependencyGraph {...LINEAR_VM} />);
    const group = screen.getByRole("group", { name: "Dependency graph" });
    // Three beads → three node buttons.
    expect(screen.getAllByRole("button")).toHaveLength(3);
    // Two dependency edges → two bezier paths in the neutral seam token.
    const paths = group.querySelectorAll("path");
    expect(paths).toHaveLength(2);
    for (const p of paths) expect(p.getAttribute("class")).toContain("stroke-seam");
  });

  it("puts the status color on the BORDER only (no saturated fill) via roleClasses", () => {
    render(<DependencyGraph {...LINEAR_VM} />);
    // The `plan` bead is Done → its border carries the status-done token, never a fill.
    const node = screen.getByRole("button", { name: /service\/plan Done/ });
    expect(node.className).toContain("border-status-done");
    expect(node.className).not.toContain("bg-status-done");
  });

  it("activates onSelectBead by click and by keyboard (a native button)", async () => {
    const onSelectBead = vi.fn();
    const user = userEvent.setup();
    render(<DependencyGraph {...LINEAR_VM} onSelectBead={onSelectBead} />);

    const build = screen.getByRole("button", { name: /service\/build/ });
    await user.click(build);
    expect(onSelectBead).toHaveBeenCalledWith("build");

    onSelectBead.mockClear();
    build.focus();
    await user.keyboard("{Enter}");
    expect(onSelectBead).toHaveBeenCalledWith("build");
  });

  it("renders an unresolved endpoint as an inert, neutral placeholder (join-skew)", () => {
    // Build a skewed VM: an edge to a bead `Beads` hasn't folded yet.
    const skewed: QueryResults = {
      beads: { query: "Beads", beads: [{ id: "A", goal: "g", project: "p", title: "service/A", description: "", acceptance_criteria: "", status: { status: "Building" }, assignee: null, provision: null, merged: false, created_at: 0n, merge: null }] },
      deps: { query: "Dependencies", edges: [{ bead: "B", depends_on: "A" }] },
    };
    const vm = buildDependencyGraphVM("g", skewed, "horizontal");
    render(<DependencyGraph {...vm} />);

    // A is a real button; B is a placeholder (no button role, dashed neutral border).
    expect(screen.getByRole("button", { name: /service\/A/ })).toBeDefined();
    expect(screen.queryByRole("button", { name: /^B/ })).toBeNull();
    const placeholder = screen.getByLabelText("B (loading)");
    expect(placeholder.className).toContain("border-ink-quaternary");
    expect(placeholder.className).toContain("border-dashed");
  });

  it("dashes a cycle back-edge", () => {
    // a→b→a is a 2-cycle; one edge is flagged back (dashed).
    const cyclic: QueryResults = {
      beads: { query: "Beads", beads: ["a", "b"].map((id) => ({ id, goal: "g", project: "p", title: id, description: "", acceptance_criteria: "", status: { status: "Building" } as const, assignee: null, provision: null, merged: false, created_at: 0n, merge: null })) },
      deps: { query: "Dependencies", edges: [{ bead: "b", depends_on: "a" }, { bead: "a", depends_on: "b" }] },
    };
    const vm = buildDependencyGraphVM("g", cyclic, "horizontal");
    render(<DependencyGraph {...vm} />);
    const dashed = Array.from(document.querySelectorAll("path")).filter((p) => p.getAttribute("stroke-dasharray"));
    expect(dashed).toHaveLength(1);
  });

  it("renders the status legend over every DomainStatus", () => {
    render(<DependencyGraph {...DIAMOND_VM} />);
    const legend = screen.getByRole("list", { name: "Status legend" });
    for (const label of ["Pending", "Building", "Reviewing", "Question", "Blocked", "Resolving", "Paused", "Done"]) {
      expect(legend.textContent).toContain(label);
    }
  });

  it("shows the empty label and no svg when the goal has no beads", () => {
    render(<DependencyGraph {...EMPTY_VM} />);
    expect(screen.getByText(EMPTY_VM.emptyLabel)).toBeDefined();
    expect(screen.queryByRole("group", { name: "Dependency graph" })).toBeNull();
  });
});
