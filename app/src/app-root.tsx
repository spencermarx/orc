// `AppRoot` — the shared core. It constructs the singleton `Gateway`, the `ShellStore`,
// and the router ONCE, and provides them ABOVE the shell swap, so all session/view
// state (the live subscription, the chrome state, the route + back-stack) survives a
// breakpoint crossing with no reconnect (the state-continuity invariant — ADR-022).
// The gateway is connected here (the transport lives in the shared core); the live Dock
// subscriptions + the R9 degraded shell are change 4b.

import { useEffect, useMemo } from "react";
import { RouterProvider } from "@tanstack/react-router";

import { Gateway, daemonUrlFromLocation } from "./gateway";
import { GatewayProvider, ShellStore, ShellStoreProvider } from "./hooks";
import { createAppRouter } from "./routes/router";

export function AppRoot() {
  const gateway = useMemo(() => new Gateway(daemonUrlFromLocation(window.location.search)), []);
  const store = useMemo(() => new ShellStore(), []);
  const router = useMemo(() => createAppRouter(), []);

  useEffect(() => {
    gateway.connect();
    return () => gateway.disconnect();
  }, [gateway]);

  return (
    <GatewayProvider gateway={gateway}>
      <ShellStoreProvider store={store}>
        <RouterProvider router={router} />
      </ShellStoreProvider>
    </GatewayProvider>
  );
}
