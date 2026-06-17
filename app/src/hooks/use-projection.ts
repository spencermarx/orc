// `useProjection` — THE one bridge between the gateway observable and React, via
// React 19's `useSyncExternalStore(gateway.subscribe, () => select(gateway.
// getSnapshot()))`. No TanStack, no Zustand: the gateway already IS the normalized
// projection + the subscriber fan-out + reconnect-resume, so a query/cache library
// would be a second store duplicating it across a drift-prone seam.
//
// SELECTOR STABILITY (the one real hook-layer hazard): the gateway rebuilds its
// snapshot object on every delta, so a naive selector would re-render every consumer
// on every unrelated delta. We cache the last (snapshot, selector, value) triple and
// re-run the selector only when the snapshot reference OR the selector identity changes;
// if the freshly-selected slice is `isEqual` to the previous value we return the
// PREVIOUS reference, so an uninterested consumer keeps a stable value and does not
// re-render. Callers pass a **stable** selector identity (a module-level fn or a
// `useCallback`), per the layer rule.
//
// The selector MUST be part of the cache key: a run-keyed selector (e.g. `s.runs[run]`)
// changes identity when its `run` flips while the SAME snapshot is read — keying on the
// snapshot alone would return the value the OLD selector computed (a stale read across a
// dock-target change). So we re-run whenever the selector reference differs.

import { useCallback, useRef, useSyncExternalStore } from "react";

import type { GatewaySnapshot } from "../gateway";
import { useGateway } from "./gateway-context";

/** Subscribe to a selected slice of the gateway snapshot with a stable identity. */
export function useProjection<T>(
  selector: (snapshot: GatewaySnapshot) => T,
  isEqual: (a: T, b: T) => boolean = Object.is,
): T {
  const gateway = useGateway();
  const cache = useRef<{
    snapshot: GatewaySnapshot;
    selector: (snapshot: GatewaySnapshot) => T;
    value: T;
  } | null>(null);

  const getSnapshot = useCallback((): T => {
    const snapshot = gateway.getSnapshot();
    const last = cache.current;
    // Same snapshot AND same selector (repeated reads within a render) → same value.
    if (last !== null && last.snapshot === snapshot && last.selector === selector) {
      return last.value;
    }
    const next = selector(snapshot);
    // A new snapshot but an equal slice (same selector) → keep the previous reference.
    if (last !== null && last.selector === selector && isEqual(last.value, next)) {
      cache.current = { snapshot, selector, value: last.value };
      return last.value;
    }
    cache.current = { snapshot, selector, value: next };
    return next;
  }, [gateway, selector, isEqual]);

  return useSyncExternalStore(gateway.subscribe, getSnapshot);
}
