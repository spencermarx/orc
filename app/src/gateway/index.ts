// Layer: gateway — the thin anti-corruption boundary.
//
// BOUNDARY (dependency-cruiser-enforced): `gateway/**` is the SOLE importer of
// `@orc/protocol` *values* (type-only imports of the wire vocabulary are allowed
// anywhere; the protocol barrel is `export type *` today, so this change imports
// types only and the rule stays dormant-but-correct). The gateway imports the wire
// types **directly as the domain types** — no parallel DTO hierarchy. Its only
// legitimate work: the WS transport, the Snapshot/Delta fold, the per-run
// `AwaitingKind` fold, the `caused_by` → War-Log projection, `CommandResult`
// surfacing, and the Fantastical relabel map. No React, no `@tanstack`.

export type { ConnectionStatus } from "./connection-status";

export { Gateway } from "./gateway";
export type { GatewaySnapshot, GatewayOptions } from "./gateway";

export {
  fold,
  initialFoldState,
  pairKey,
  STREAM_RING_CAPACITY,
  WAR_LOG_CAPACITY,
} from "./fold";
export type { FoldState, FoldResult, RunRecord, AgentStreamRing } from "./fold";

export { entityForEvent, appendWarLog, EMPTY_WAR_LOG } from "./war-log";
export type { WarLogEntry, WarLogProjection } from "./war-log";

export {
  WebSocketTransport,
  webSocketTransportFactory,
  daemonUrlFromLocation,
} from "./transport";
export type { Transport, TransportFactory, TransportHandlers } from "./transport";

export { CHROME_LABELS, relabel } from "./relabel";
