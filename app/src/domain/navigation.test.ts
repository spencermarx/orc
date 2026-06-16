// The breadcrumb canonical-path model — the pure half of the "golden nav" pins (the
// router-driven half lives in `shell/nav.test.tsx`). These assert the structural
// invariant the whole back-stack rides on: breadcrumb = canonical ancestor path of
// the current node, current segment last, ids from the machine-truth params.

import { describe, expect, it } from "vitest";

import { canonicalChain, canonicalCrumbs, type NodeLocation } from "./navigation";

const BEAD: NodeLocation = { node: "Bead", projectId: "X", goalId: "Y", beadId: "Z" };

describe("canonicalCrumbs — the breadcrumb back-stack model", () => {
  it("deep-link-seed: a bead resolves to its full canonical ancestor path", () => {
    const crumbs = canonicalCrumbs(BEAD);
    expect(crumbs.map((c) => [c.term, c.id])).toEqual([
      ["Workspace", null],
      ["Project", "X"],
      ["Goal", "Y"],
      ["Bead", "Z"],
    ]);
    // Only the current (leaf) node is marked current.
    expect(crumbs.map((c) => c.isCurrent)).toEqual([false, false, false, true]);
  });

  it("drill-push: a goal's crumbs are its project's crumbs plus one pushed segment", () => {
    const project = canonicalCrumbs({ node: "Project", projectId: "X" });
    const goal = canonicalCrumbs({ node: "Goal", projectId: "X", goalId: "Y" });
    // The parent prefix is preserved by-identity-of-shape; drilling only appends.
    expect(goal.slice(0, project.length).map((c) => [c.term, c.id])).toEqual(
      project.map((c) => [c.term, c.id]),
    );
    expect(goal).toHaveLength(project.length + 1);
    expect(goal.at(-1)).toMatchObject({ term: "Goal", id: "Y", isCurrent: true });
  });

  it("jump-rewrite-canonical: crumbs depend only on the target, never on any origin", () => {
    const fromShallow = canonicalCrumbs({ node: "Bead", projectId: "A", goalId: "B", beadId: "C" });
    const target = canonicalCrumbs({ node: "Bead", projectId: "A", goalId: "B", beadId: "C" });
    // A jump from anywhere into A/B/C yields A/B/C — no jump-origin segment survives.
    expect(fromShallow).toEqual(target);
    expect(target.map((c) => c.id)).toEqual([null, "A", "B", "C"]);
  });

  it("segment-click-back: each non-current crumb carries its canonical-ancestor location", () => {
    const crumbs = canonicalCrumbs(BEAD);
    // Clicking the Goal segment must navigate to the Goal location (the canonical
    // ancestor), never to a jump origin.
    expect(crumbs[2]?.location).toEqual({ node: "Goal", projectId: "X", goalId: "Y" });
    expect(crumbs[1]?.location).toEqual({ node: "Project", projectId: "X" });
    expect(crumbs[0]?.location).toEqual({ node: "Workspace" });
  });

  it("the Inbox is a direct Workspace child, off the entity spine", () => {
    expect(canonicalChain({ node: "Inbox" })).toEqual([{ node: "Workspace" }, { node: "Inbox" }]);
  });

  it("the Workspace (Hub) is the lone-segment root", () => {
    const crumbs = canonicalCrumbs({ node: "Workspace" });
    expect(crumbs).toHaveLength(1);
    expect(crumbs[0]).toMatchObject({ term: "Workspace", id: null, isCurrent: true });
  });
});
