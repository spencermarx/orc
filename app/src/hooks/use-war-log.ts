// `useWarLog()` — the folded War-Log projection (the bounded entry ring + the
// `byCorrelation` provenance index). 3b exposes the projection the Phase-5 Dock will
// render; the per-entry row view-model (an `EventKind` → human label map) lands with
// the Dock organism. (BF-3: the War-Log is delta-only — a cold dock is empty until new
// activity; a `RecentActivity` cold-seed query is the Phase-5 backend predecessor.)

import type { GatewaySnapshot } from "../gateway";
import type { WarLogProjection } from "../gateway";
import { useProjection } from "./use-projection";

const selectWarLog = (s: GatewaySnapshot): WarLogProjection => s.warLog;

export function useWarLog(): WarLogProjection {
  return useProjection(selectWarLog);
}
