// `useRejectionToasts()` — the R9 Rejected-toast seam. It watches the authoritative
// `commandResults` map and pushes a toast for each newly-arrived `Rejected{reason}`
// onto the shell-store toast queue (a `Toaster` renders it). **No optimistic rollback**
// (ADR-019): the toast only *surfaces* the rejection; the authoritative deltas fold the
// real state anyway, so there is nothing to roll back. `Applied`/`Duplicate` are silent.
//
// Headless (returns void); the effect runs at the composition root.

import { useEffect, useRef } from "react";

import { commandOutcomeTreatment } from "../domain";
import type { GatewaySnapshot } from "../gateway";
import { useShellDispatch } from "./shell-store";
import { useProjection } from "./use-projection";

const selectCommandResults = (s: GatewaySnapshot): GatewaySnapshot["commandResults"] =>
  s.commandResults;

export function useRejectionToasts(): void {
  const results = useProjection(selectCommandResults);
  const dispatch = useShellDispatch();
  // The command keys already surfaced as a toast — so a re-render never re-pushes one.
  const seen = useRef<Set<string>>(new Set());

  useEffect(() => {
    for (const [key, outcome] of Object.entries(results)) {
      if (seen.current.has(key)) continue;
      seen.current.add(key);
      const treated = commandOutcomeTreatment(outcome);
      if (treated.kind === "Error") {
        dispatch({ type: "pushToast", toast: { id: key, tone: "error", message: treated.reason } });
      }
    }
  }, [results, dispatch]);
}
