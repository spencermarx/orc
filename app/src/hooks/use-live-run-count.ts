// `useLiveRunCount()` — the "N live" count: the number of runs in a live health state
// (anything but `Dead`) from the folded Fleet roster. The shell's live indicator pairs
// this with `useConnection()` — the connection gates the nub pulse (a dead daemon shows
// none), this supplies N (the two sources are never conflated).

import type { GatewaySnapshot } from "../gateway";
import { useProjection } from "./use-projection";

const selectLiveRunCount = (s: GatewaySnapshot): number =>
  Object.values(s.runs).filter((r) => r.runState !== "Dead").length;

export function useLiveRunCount(): number {
  return useProjection(selectLiveRunCount);
}
