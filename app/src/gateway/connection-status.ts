// The typed connection-status union — the headless half of the R9 daemon-
// disconnected degraded shell. Replaces the ad-hoc `ConnectionStatus` string the
// deleted `ws-client.ts` carried; the `--color-shell-degraded` / `--color-seam-
// reconnect` tokens reserved in change 1 bind to it in the change-4 shell. There
// must be no untyped connection state left behind.

export type ConnectionStatus = "Connecting" | "Connected" | "Reconnecting" | "Disconnected";
