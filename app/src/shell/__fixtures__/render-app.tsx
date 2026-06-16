// Test harness (NOT shipped) — renders the real shell composition root over the real
// router + providers, with an injected memory history and a no-op gateway transport
// (zero live data — 4a proves navigation correctness). Lives under `__fixtures__` so
// it is excluded from tsc/eslint/dep-cruiser, and is imported only by `*.test.tsx`.

import { type ReactElement } from "react";
import { RouterProvider, createMemoryHistory } from "@tanstack/react-router";
import { render } from "@testing-library/react";

import { Gateway } from "../../gateway";
import { GatewayProvider, ShellStore, ShellStoreProvider } from "../../hooks";
import { createAppRouter } from "../../routes/router";

/** A no-op transport — the gateway stays Disconnected (4a renders with zero live data). */
const inertTransport = () => ({ open() {}, send() {}, close() {} });

export type RenderedApp = {
  router: ReturnType<typeof createAppRouter>;
  store: ShellStore;
};

/** A controllable `matchMedia` stub (jsdom has none) — flip the breakpoint at will. */
export function installMatchMedia(initialDesktop: boolean): { set(desktop: boolean): void } {
  let matches = initialDesktop;
  const listeners = new Set<(event: MediaQueryListEvent) => void>();
  const mql = {
    get matches() {
      return matches;
    },
    media: "",
    onchange: null,
    addEventListener: (_: string, listener: (event: MediaQueryListEvent) => void) =>
      listeners.add(listener),
    removeEventListener: (_: string, listener: (event: MediaQueryListEvent) => void) =>
      listeners.delete(listener),
    addListener: (listener: (event: MediaQueryListEvent) => void) => listeners.add(listener),
    removeListener: (listener: (event: MediaQueryListEvent) => void) => listeners.delete(listener),
    dispatchEvent: () => true,
  };
  window.matchMedia = (() => mql) as unknown as typeof window.matchMedia;
  return {
    set(desktop: boolean) {
      matches = desktop;
      for (const listener of listeners) listener({ matches } as MediaQueryListEvent);
    },
  };
}

/** Render the shell at `initialEntries`, returning the router + store for assertions. */
export function renderApp(initialEntries: string[] = ["/"]): RenderedApp {
  const history = createMemoryHistory({ initialEntries });
  const router = createAppRouter(history);
  const gateway = new Gateway("ws://test", { transportFactory: inertTransport });
  const store = new ShellStore();
  const tree: ReactElement = (
    <GatewayProvider gateway={gateway}>
      <ShellStoreProvider store={store}>
        <RouterProvider router={router} />
      </ShellStoreProvider>
    </GatewayProvider>
  );
  render(tree);
  return { router, store };
}
