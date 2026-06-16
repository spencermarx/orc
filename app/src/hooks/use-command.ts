// `useCommand` / `useCommandResult` — the command intent + read-your-writes surface.
//
// `useCommand().send(kind)` mints a fresh `newIdempotencyKey()` per distinct intent,
// uses it as BOTH the command id (which correlates the `CommandResult`) and the
// idempotency key (re-delivery of the same key applies once → the wire `Duplicate`),
// and returns the key so the caller can reuse it on a retry and read its outcome.
//
// `useCommandResult(key)` surfaces the authoritative `CommandResult` via a snapshot
// selector → `commandOutcomeTreatment`: `Rejected{reason}` becomes an inline error;
// `Applied`/`Duplicate` are silent. **No optimistic mutation layer** — the deltas fold
// the real state into the snapshot anyway; there is nothing to roll back.

import { useCallback, useMemo } from "react";

import type { CommandKind, IdempotencyKey } from "@orc/protocol";
import { commandOutcomeTreatment, newIdempotencyKey, type CommandOutcomeTreatment } from "../domain";
import type { GatewaySnapshot } from "../gateway";
import { useGateway } from "./gateway-context";
import { useProjection } from "./use-projection";

export type UseCommand = {
  /** Issue a command; returns its idempotency key (reuse it on retry / to read the outcome). */
  send: (kind: CommandKind, reuseKey?: IdempotencyKey) => IdempotencyKey;
};

export function useCommand(): UseCommand {
  const gateway = useGateway();
  const send = useCallback(
    (kind: CommandKind, reuseKey?: IdempotencyKey): IdempotencyKey => {
      const key = reuseKey ?? newIdempotencyKey();
      gateway.sendCommand({ id: key, idempotency_key: key, kind });
      return key;
    },
    [gateway],
  );
  return useMemo(() => ({ send }), [send]);
}

/** The treated outcome for a command key — `null` until the `CommandResult` lands. */
export function useCommandResult(key: IdempotencyKey | null): CommandOutcomeTreatment | null {
  const selector = useCallback(
    (s: GatewaySnapshot) => (key === null ? null : (s.commandResults[key] ?? null)),
    [key],
  );
  const outcome = useProjection(selector);
  return useMemo(() => (outcome === null ? null : commandOutcomeTreatment(outcome)), [outcome]);
}
