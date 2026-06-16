// The React bindings for the shell store — the provider (mounted in the shared core,
// ABOVE the shell swap, so the state-continuity invariant holds) + the selector hooks.
// The pure store/reducer/types live in `shell-store-core.ts` (React-free, mirroring
// `gateway.ts` ⇄ `gateway-context.tsx`).

import { createContext, useCallback, useContext, useRef, useSyncExternalStore, type ReactNode } from "react";

import { ShellStore, type ShellAction, type ShellState } from "./shell-store-core";

export {
  ShellStore,
  reduceShell,
  INITIAL_SHELL_STATE,
  type ShellState,
  type ShellAction,
  type BeadView,
  type Toast,
} from "./shell-store-core";

const ShellStoreContext = createContext<ShellStore | null>(null);

export function ShellStoreProvider({
  store,
  children,
}: {
  store: ShellStore;
  children: ReactNode;
}): ReactNode {
  return <ShellStoreContext.Provider value={store}>{children}</ShellStoreContext.Provider>;
}

/** The provided `ShellStore` — throws outside a `<ShellStoreProvider>`. */
export function useShellStore(): ShellStore {
  const store = useContext(ShellStoreContext);
  if (store === null) {
    throw new Error("useShellStore must be used within a <ShellStoreProvider>");
  }
  return store;
}

/**
 * Subscribe to a selected slice of the shell state with a stable identity (the same
 * cache-the-last-pair trick `useProjection` uses, so an uninterested consumer keeps a
 * stable reference and does not re-render). Pass a stable selector identity.
 */
export function useShellState<T>(
  selector: (state: ShellState) => T,
  isEqual: (a: T, b: T) => boolean = Object.is,
): T {
  const store = useShellStore();
  const cache = useRef<{ state: ShellState; value: T } | null>(null);

  const getSnapshot = useCallback((): T => {
    const state = store.getSnapshot();
    const last = cache.current;
    if (last !== null && last.state === state) return last.value;
    const next = selector(state);
    if (last !== null && isEqual(last.value, next)) {
      cache.current = { state, value: last.value };
      return last.value;
    }
    cache.current = { state, value: next };
    return next;
  }, [store, selector, isEqual]);

  return useSyncExternalStore(store.subscribe, getSnapshot);
}

/** The typed dispatch — the only way chrome state mutates. */
export function useShellDispatch(): (action: ShellAction) => void {
  return useShellStore().dispatch;
}
