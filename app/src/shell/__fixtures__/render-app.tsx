// Test harness (NOT shipped) — renders the real shell composition root over the real
// router + providers, with an injected memory history and a no-op gateway transport
// (zero live data — 4a proves navigation correctness). Lives under `__fixtures__` so
// it is excluded from tsc/eslint/dep-cruiser, and is imported only by `*.test.tsx`.

import { type ReactElement } from "react";
import { RouterProvider, createMemoryHistory } from "@tanstack/react-router";
import { render } from "@testing-library/react";

import type { ServerMessage } from "@orc/protocol";
import { Gateway } from "../../gateway";
import type { Transport, TransportHandlers } from "../../gateway";
import { GatewayProvider, ShellStore, ShellStoreProvider } from "../../hooks";
import { createAppRouter } from "../../routes/router";

/** A no-op transport — the gateway stays Disconnected (4a renders with zero live data). */
const inertTransport = () => ({ open() {}, send() {}, close() {} });

/**
 * A CONTROLLABLE transport for the R9 resilience tests — captures the gateway's
 * handlers so a test can drive the connection lifecycle (open → Connected, close →
 * Reconnecting) and inject typed `ServerMessage`s (e.g. a `Rejected` CommandResult)
 * deterministically, with no real socket and no timers.
 */
export type TransportController = {
  open(): void;
  message(msg: ServerMessage): void;
  close(): void;
};

function controllableTransport(): { factory: () => Transport; controller: TransportController } {
  let handlers: TransportHandlers | null = null;
  const transport: Transport = {
    open(h) {
      handlers = h;
    },
    send() {},
    close() {},
  };
  return {
    factory: () => transport,
    controller: {
      open: () => handlers?.onOpen(),
      message: (msg) => handlers?.onMessage(msg),
      close: () => handlers?.onClose(),
    },
  };
}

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

export type RenderedLiveShell = RenderedApp & {
  gateway: Gateway;
  transport: TransportController;
};

/**
 * Render the shell over a CONTROLLABLE transport, returning the gateway + a controller
 * the R9 tests drive (`connect()` → Connecting, `open()` → Connected, `close()` →
 * Reconnecting, `disconnect()` → Disconnected) and inject server messages through. The
 * caller drives `gateway.connect()` inside `act()` (so the status update is flushed).
 */
export function renderLiveShell(initialEntries: string[] = ["/"]): RenderedLiveShell {
  const history = createMemoryHistory({ initialEntries });
  const router = createAppRouter(history);
  const { factory, controller } = controllableTransport();
  const gateway = new Gateway("ws://test", { transportFactory: factory });
  const store = new ShellStore();
  const tree: ReactElement = (
    <GatewayProvider gateway={gateway}>
      <ShellStoreProvider store={store}>
        <RouterProvider router={router} />
      </ShellStoreProvider>
    </GatewayProvider>
  );
  render(tree);
  return { router, store, gateway, transport: controller };
}
