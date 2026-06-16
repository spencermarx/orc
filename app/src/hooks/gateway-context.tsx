// The React context that carries the singleton `Gateway` observable down the tree.
// A composition root (the walking-skeleton `App`, the scripted-lane harness, and the
// Phase-5 shell) constructs ONE `Gateway` and provides it; every hook reads it via
// `useGateway`. This is the only React⇄gateway wiring point — the gateway itself stays
// framework-agnostic (zero React import).

import { createContext, useContext, type ReactNode } from "react";

import type { Gateway } from "../gateway";

const GatewayContext = createContext<Gateway | null>(null);

export function GatewayProvider({
  gateway,
  children,
}: {
  gateway: Gateway;
  children: ReactNode;
}): ReactNode {
  return <GatewayContext.Provider value={gateway}>{children}</GatewayContext.Provider>;
}

/** The provided `Gateway` — throws if a hook is used outside a `GatewayProvider`. */
export function useGateway(): Gateway {
  const gateway = useContext(GatewayContext);
  if (gateway === null) {
    throw new Error("useGateway must be used within a <GatewayProvider>");
  }
  return gateway;
}
