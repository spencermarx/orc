// Positioned dependency-graph view-models for the `<DependencyGraph>` stories + tests.
// Built through the SAME pure path the hook uses (`buildDependencyGraphVM` over fixture
// `QueryResults`) so the geometry the VR baselines capture is exactly what `useDependency
// Graph` resolves — no hand-placed coordinates, no drift. Fixtures are dev scaffolding
// (this `__fixtures__` dir is excluded from the layer-boundary gate), so reaching into
// `hooks/`/`domain/` to assemble realistic data here is allowed; the shipped component
// stays props-only.

import type { BeadView, DependencyEdge, DomainStatus, GoalId, QueryResultKind } from "@orc/protocol";
import { buildDependencyGraphVM } from "../../../hooks";
import type { QueryResults } from "../../../domain";
import type { DependencyGraphVM } from "../DependencyGraph";

const G: GoalId = "goal-demo";

function bead(id: string, status: DomainStatus = { status: "Building" }): BeadView {
  return {
    id,
    goal: G,
    project: "proj-demo",
    title: `service/${id}`,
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

const edge = (depOn: string, dependent: string): DependencyEdge => ({ bead: dependent, depends_on: depOn });

/** Assemble a `QueryResults` map from a bead list + edge list (two independent topics). */
function results(beads: BeadView[], edges: DependencyEdge[]): QueryResults {
  const beadsKind: QueryResultKind = { query: "Beads", beads };
  const depsKind: QueryResultKind = { query: "Dependencies", edges };
  return { "beads-demo": beadsKind, "deps-demo": depsKind };
}

/** Build a positioned VM for a bead/edge fixture (horizontal unless `vertical`). */
function vmOf(beads: BeadView[], edges: DependencyEdge[], vertical = false): DependencyGraphVM {
  return buildDependencyGraphVM(G, results(beads, edges), vertical ? "vertical" : "horizontal");
}

export const EMPTY_VM = vmOf([], []);

export const LINEAR_VM = vmOf(
  [bead("plan", { status: "Done" }), bead("build"), bead("review", { status: "Reviewing", round: 2 })],
  [edge("plan", "build"), edge("build", "review")],
);

export const FAN_OUT_VM = vmOf(
  [bead("root", { status: "Done" }), bead("api"), bead("web"), bead("cli"), bead("docs", { status: "Pending" })],
  [edge("root", "api"), edge("root", "web"), edge("root", "cli"), edge("root", "docs")],
);

export const DIAMOND_VM = vmOf(
  [
    bead("schema", { status: "Done" }),
    bead("server"),
    bead("client"),
    bead("e2e", { status: "Pending" }),
  ],
  [edge("schema", "server"), edge("schema", "client"), edge("server", "e2e"), edge("client", "e2e")],
);

export const MULTI_ROOT_VM = vmOf(
  [
    bead("auth", { status: "Done" }),
    bead("billing", { status: "Blocked" }),
    bead("session"),
    bead("invoice", { status: "Resolving" }),
  ],
  [edge("auth", "session"), edge("billing", "invoice")],
);

export const DISCONNECTED_VM = vmOf(
  [bead("ingest"), bead("transform"), bead("orphan", { status: "Paused" })],
  [edge("ingest", "transform")],
);

export const ROTATED_VM = vmOf(
  [bead("root", { status: "Done" }), bead("api"), bead("web"), bead("cli", { status: "Question" })],
  [edge("root", "api"), edge("root", "web"), edge("root", "cli")],
  true,
);

// One node per `DomainStatus` (a fan-out so each border color is visible at once) — the
// status-border legend's living record.
export const STATUS_SPREAD_VM = vmOf(
  [
    bead("hub", { status: "Building" }),
    bead("pending", { status: "Pending" }),
    bead("building", { status: "Building" }),
    bead("reviewing", { status: "Reviewing", round: 1 }),
    bead("question", { status: "Question" }),
    bead("blocked", { status: "Blocked" }),
    bead("resolving", { status: "Resolving" }),
    bead("paused", { status: "Paused" }),
    bead("done", { status: "Done" }),
  ],
  ["pending", "building", "reviewing", "question", "blocked", "resolving", "paused", "done"].map((s) =>
    edge("hub", s),
  ),
);
