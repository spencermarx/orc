// `useWarLog()` — the folded War-Log projection (the bounded entry ring + the
// `byCorrelation` provenance index). The Dock organism renders it via the per-entry
// `warLogRowLabel` map. BF-3 cold-seed (delivered): the gateway auto-issues
// `RecentActivity{project, limit=30}` on a `(project, Fleet)` subscribe, and each row
// folds through `mergeWarLog` idempotently by `(topic, seq)` — so a cold dock shows the
// seeded tail (not "No recent activity yet") and a live/seed overlap dedups to one entry.

import type { WarLogProjection } from "../domain";
import type { GatewaySnapshot } from "../gateway";
import { useProjection } from "./use-projection";

const selectWarLog = (s: GatewaySnapshot): WarLogProjection => s.warLog;

export function useWarLog(): WarLogProjection {
  return useProjection(selectWarLog);
}
