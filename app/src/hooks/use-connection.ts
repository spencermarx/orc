// `useConnection` — the typed `ConnectionStatus` off the snapshot. The headless half
// of the R9 daemon-disconnected degraded shell (the shell that consumes it is Phase-5).

import type { ConnectionStatus, GatewaySnapshot } from "../gateway";
import { useProjection } from "./use-projection";

const selectConnection = (s: GatewaySnapshot): ConnectionStatus => s.connection;

export function useConnection(): ConnectionStatus {
  return useProjection(selectConnection);
}
