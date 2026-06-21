// `useSlot(id)` — read ONE seeded query slot by its `Query.id`, as an independently
// stable reference. The gateway's snapshot rebuilds its `queryResults` MAP reference on
// every `QueryResult` arrival (`seedQuery` spreads `{ ...queryResults, [id]: kind }`),
// so a consumer reading the whole map re-derives on every unrelated query tick (the
// design's Risk #2 / SF-1). Reading a single slot returns that slot's own reference,
// which changes ONLY when that query's result updates — so a per-goal cost tick no
// longer invalidates the rest of the bento.
//
// The caller owns the id convention (it issued the query via `useQuery`); the pure
// `domain/` slot-narrowers (`goalsFromSlot`/`beadsFromSlot`/…) turn the slot into typed
// data without the gateway-id strings leaking into `domain/`.

import { useCallback } from "react";

import type { QuerySlot } from "../domain";
import type { GatewaySnapshot } from "../gateway";
import { useProjection } from "./use-projection";

export function useSlot(id: string | null): QuerySlot {
  const select = useCallback(
    (s: GatewaySnapshot): QuerySlot => (id === null ? undefined : s.queryResults[id]),
    [id],
  );
  return useProjection(select);
}
