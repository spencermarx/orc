// `useProtocolErrorToasts()` — the R9 protocol-error seam (N-1). It watches the gateway's
// latest `WireError` (`Unauthorized`/`UnknownTopic`/`BadRequest`) and pushes a toast for
// each newly-arrived one onto the shell-store toast queue (a `Toaster` renders it). This
// is the **connection layer** the fold's `Error` arm defers to — a protocol error is a
// GLOBAL signal (not per-query: `QueryResultKind` has no in-band error arm), so it is
// surfaced ONCE here, never as a per-surface "error" acceptance state. Mirrors
// `useRejectionToasts`; headless (returns void), runs at the composition root.

import { useEffect, useRef } from "react";

import type { WireError } from "@orc/protocol";
import { wireErrorLabel } from "../domain";
import type { GatewaySnapshot } from "../gateway";
import { useShellDispatch } from "./shell-store";
import { useProjection } from "./use-projection";

const selectLastError = (s: GatewaySnapshot): WireError | null => s.lastError;

export function useProtocolErrorToasts(): void {
  const lastError = useProjection(selectLastError);
  const dispatch = useShellDispatch();
  // A fresh wire object arrives per `Error` message, so ref-equality fires the toast
  // exactly once per protocol error; a monotonic counter keys each toast uniquely.
  const seen = useRef<WireError | null>(null);
  const counter = useRef(0);

  useEffect(() => {
    if (lastError === null || seen.current === lastError) return;
    seen.current = lastError;
    counter.current += 1;
    dispatch({
      type: "pushToast",
      toast: { id: `wire-error-${counter.current}`, tone: "error", message: wireErrorLabel(lastError) },
    });
  }, [lastError, dispatch]);
}
