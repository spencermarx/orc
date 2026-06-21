// `useCost(scope)` — the §27 cost view-model: it issues the server-rolled `Cost{scope}`
// query and reads the honest availability union (`Known`/`Estimated`/`Unavailable`)
// back via the pure `costFromSlot` narrower over that scope's own `cost:` slot (SF-1:
// a per-slice read, so one scope's cost tick does not invalidate other consumers). Cost
// is **server-rolled, never client-summed** (§28). Returns the raw `CostFigure` (or
// `null` until seeded); the surface resolves the pill label via `costRollupLabel` (so a
// missing figure renders "cost unavailable", never a fabricated `$0`).

import type { CostFigure, EntityRef } from "@orc/protocol";
import { costFromSlot, costQueryId } from "../domain";
import { useQuery } from "./use-query";
import { useSlot } from "./use-slot";

export function useCost(scope: EntityRef): CostFigure | null {
  const id = costQueryId(scope);
  useQuery({ id, kind: { query: "Cost", scope } });
  return costFromSlot(useSlot(id));
}
