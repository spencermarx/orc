// `useQuery` — a mount-scoped standing point-query over the gateway's ref-counted
// `query()`. The non-topic reads a surface seeds (Goals / GoalHistory / Cost / Beads /
// Roster) flow through the same seed→fold→snapshot path as topic subscriptions — there
// is NO separate fetch/cache idiom (the cut TanStack would re-introduce one). The result
// lands in `queryResults`, read back via `useProjection` + a `domain/` selector. A `null`
// query is a no-op (the caller has nothing to issue yet). React 19 Strict-Mode's
// double-mount is balanced by the gateway-owned ref-count.

import { useEffect, useRef } from "react";

import type { Query } from "@orc/protocol";
import { useGateway } from "./gateway-context";

export function useQuery(query: Query | null): void {
  const gateway = useGateway();
  const id = query?.id ?? null;

  // The query object is re-created each render; the ref supplies the latest without
  // widening the deps, so the effect re-issues only when the query id changes.
  const queryRef = useRef(query);
  queryRef.current = query;

  useEffect(() => {
    const q = queryRef.current;
    if (q === null) return;
    return gateway.query(q);
  }, [gateway, id]);
}
