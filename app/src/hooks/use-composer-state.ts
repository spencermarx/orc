// `useComposerState(run)` — the per-run `ComposerState` view-model. Delegates entirely
// to the pure `composerStateFor` derivation over the folded run record (runState +
// the G2 `AwaitingKind` + role); a missing run (no inhabiting agent) yields the
// `OrchestratorDirective` arm. No logic in the hook body.

import { useCallback, useMemo } from "react";

import type { RunId } from "@orc/protocol";
import { composerStateFor, type ComposerState } from "../domain";
import type { GatewaySnapshot, RunRecord } from "../gateway";
import { useProjection } from "./use-projection";

export function useComposerState(run: RunId): ComposerState {
  const selectRun = useCallback(
    (s: GatewaySnapshot): RunRecord | null => s.runs[run] ?? null,
    [run],
  );
  const record = useProjection(selectRun);
  return useMemo(() => {
    if (record === null) return composerStateFor("Idle", null, "Engineer", false);
    return composerStateFor(record.runState, record.awaiting, record.role ?? "Engineer", true);
  }, [record]);
}
