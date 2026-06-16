// `useAgentStream(run)` — the ephemeral `AgentStreamRing` (raw chunks) → the parsed
// `StreamLine[]` view-model, folded **incrementally**. A per-run carried parser state
// lives in a ref; each render parses only the newly-appended chunks
// (`chunks.slice(parsedLen)`) — O(new bytes), never O(ring). On the `reconnected`
// edge it resets the carry and surfaces the honest seam (it never fabricates the lost
// scrollback across the gap). The completed-line buffer is bounded inside the parser.

import { useCallback, useMemo, useRef } from "react";

import type { RunId } from "@orc/protocol";
import type { GatewaySnapshot } from "../gateway";
import type { AgentStreamRing } from "../gateway";
import type { StreamLine } from "../view";
import { createCarry, feed, render, type Carry } from "./ansi/parser";
import { useProjection } from "./use-projection";

export type AgentStream = {
  lines: readonly StreamLine[];
  /** Whether the terminal cursor is currently shown (the bead card blinks it when live). */
  cursor: boolean;
  /** The honest loss-on-reconnect seam — the props-only `TerminalStream` renders it. */
  reconnected: boolean;
};

const EMPTY: AgentStream = { lines: [], cursor: true, reconnected: false };

type StreamCarry = {
  carry: Carry;
  /** How many ring chunks have been folded (the tail-parse cursor). */
  parsedLen: number;
  /** The last ring `chunks` reference parsed (the gateway hands a new array per append). */
  chunksRef: readonly string[] | null;
  reconnected: boolean;
};

export function useAgentStream(run: RunId): AgentStream {
  const selectRing = useCallback(
    (s: GatewaySnapshot): AgentStreamRing | null => s.streams[run] ?? null,
    [run],
  );
  const ring = useProjection(selectRing);

  const ref = useRef<StreamCarry | null>(null);
  if (ref.current === null) {
    ref.current = { carry: createCarry(), parsedLen: 0, chunksRef: null, reconnected: false };
  }

  return useMemo(() => {
    const state = ref.current as StreamCarry;
    if (ring === null) {
      if (state.chunksRef !== null) {
        state.carry = createCarry();
        state.parsedLen = 0;
        state.chunksRef = null;
        state.reconnected = false;
      }
      return EMPTY;
    }

    // The reconnect edge: discard the pre-gap carry and re-parse the available tail
    // fresh (a partial line / open SGR from before the gap must not bleed across).
    if (ring.reconnected && !state.reconnected) {
      state.carry = createCarry();
      state.parsedLen = 0;
    }
    state.reconnected = ring.reconnected;

    const chunks = ring.chunks;
    if (chunks !== state.chunksRef) {
      let start = state.parsedLen;
      if (chunks.length < state.parsedLen) {
        // The ring shrank/replaced (unexpected) → re-parse from scratch.
        state.carry = createCarry();
        start = 0;
      } else if (chunks.length === state.parsedLen && state.chunksRef !== null) {
        // The ring is at its cap: one chunk slid in while the length held constant —
        // parse just the newest. (Bounded loss of older lines is the ring's design.)
        start = Math.max(0, chunks.length - 1);
      }
      feed(state.carry, chunks.slice(start));
      state.parsedLen = chunks.length;
      state.chunksRef = chunks;
    }

    const out = render(state.carry);
    return { lines: out.lines, cursor: out.cursorVisible, reconnected: ring.reconnected };
  }, [ring]);
}
