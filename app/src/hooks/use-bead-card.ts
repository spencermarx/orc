// `useBeadCard(runId): BeadCardVM` — the fully-resolved bead-card view-model (incl.
// the parsed stream lines). It joins the snapshot slices a bead card needs — the
// inhabiting run record, the parsed AgentStream, and the seeded bead/roster/cost
// query results — and resolves every display value through a pure `domain/` function
// (status chip, run-state treatment, merge tag, cost label, age). The hook body only
// wires; the derivations live in `domain/` and the parser (no logic here). It returns
// a plain view-model (no JSX); the props-only `<BeadCard {...vm}/>` renders it. The
// connected composition (this hook + the molecule) is a Phase-5 / composition-root
// concern — no fifth `features/` layer.

import { useCallback, useMemo } from "react";

import type { CostFigure, Harness, RunId, RunState } from "@orc/protocol";
import {
  beadForRun,
  beadMergeState,
  costFigureFor,
  costFigureLabel,
  formatAge,
  mergeStateTag,
  rosterFrom,
  runStateToTreatment,
  statusToChip,
  type QueryResults,
} from "../domain";
import type { GatewaySnapshot, RunRecord } from "../gateway";
import type { BeadCardVM } from "../view";
import { useAgentStream, type AgentStream } from "./use-agent-stream";
import { useProjection } from "./use-projection";

/** The bead-card mini-terminal renders the last few lines (no virtualization — R14). */
const BEAD_LINES = 6;
const COST_UNAVAILABLE: CostFigure = { availability: "Unavailable" };

const selectQueryResults = (s: GatewaySnapshot): QueryResults => s.queryResults;

export function useBeadCard(run: RunId): BeadCardVM {
  const selectRun = useCallback(
    (s: GatewaySnapshot): RunRecord | null => s.runs[run] ?? null,
    [run],
  );
  const record = useProjection(selectRun);
  const queryResults = useProjection(selectQueryResults);
  const stream = useAgentStream(run);

  return useMemo(
    () => buildBeadCardVM(run, record, queryResults, stream, Date.now()),
    [run, record, queryResults, stream],
  );
}

/** Assemble the VM, delegating every resolved value to a pure `domain/` function. */
function buildBeadCardVM(
  run: RunId,
  record: RunRecord | null,
  queryResults: QueryResults,
  stream: AgentStream,
  now: number,
): BeadCardVM {
  const bead = beadForRun(queryResults, run);
  const harness: Harness = record?.harness ?? "Fake";
  const runState: RunState = record?.runState ?? "Idle";

  const status = statusToChip(bead?.status ?? { status: "Pending" });
  const attention =
    bead !== null && (bead.status.status === "Question" || bead.status.status === "Blocked");
  const merge =
    bead !== null ? mergeStateTag(beadMergeState(bead, rosterFrom(queryResults))) : null;
  const figure: CostFigure =
    bead !== null
      ? (costFigureFor(queryResults, { entity: "Bead", id: bead.id }) ?? COST_UNAVAILABLE)
      : COST_UNAVAILABLE;
  const cost = costFigureLabel(figure, harness);

  return {
    title: bead?.title ?? record?.role ?? "Run",
    stateTreatment: runStateToTreatment(runState),
    status: { label: status.label, treatment: status.treatment },
    lines: stream.lines.slice(-BEAD_LINES),
    cursor: stream.cursor && (runState === "Working" || runState === "Awaiting"),
    reconnected: stream.reconnected,
    attention,
    worktree: bead?.provision?.worktree ?? null,
    age: bead !== null ? formatAge(bead.created_at, now) : "—",
    cost: { label: cost.label, treatment: cost.treatment },
    mergeTag: merge === null ? null : { label: merge.label, treatment: merge.treatment },
  };
}
