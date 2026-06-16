// Terminal-stream fixtures — the in-terminal **semantic glyphs** ($ › ✓ ! ⚠ ✕)
// live here as DATA (the parser in 3b emits them; the View block just renders
// them). This module is dev/test scaffolding under `__fixtures__`, so it is
// eslint-ignored (the glyphs are not authored into a shipped component) and
// dep-cruiser-excluded — exactly the "scoped allowance" the anti-slop register
// reserved for the terminal primitive. Ids/timestamps are literal (no live clock
// that would diff a snapshot).

import type { StreamLine } from "../TerminalStream";

export const STREAMING_LINES: readonly StreamLine[] = [
  { id: "l1", segments: [{ text: "$ ", tone: "primary-action" }, { text: "cargo test --workspace" }] },
  { id: "l2", segments: [{ text: "   Compiling orc-engine v0.1.0" }] },
  { id: "l3", segments: [{ text: "› ", tone: "ink-tertiary" }, { text: "running 42 tests" }] },
  { id: "l4", segments: [{ text: "✓ ", tone: "stream-success" }, { text: "engine::fold ok" }] },
  { id: "l5", segments: [{ text: "✓ ", tone: "stream-success" }, { text: "store::outbox ok" }] },
];

export const ATTENTION_LINES: readonly StreamLine[] = [
  { id: "a1", segments: [{ text: "⚠ ", tone: "state-awaiting" }, { text: "Permission required:" }] },
  { id: "a2", segments: [{ text: "  write src/main.rs ?", emphasis: "bold" }] },
];

export const FAILURE_LINES: readonly StreamLine[] = [
  { id: "f1", segments: [{ text: "✕ ", tone: "status-blocked" }, { text: "engine::review failed" }] },
  { id: "f2", segments: [{ text: "  expected Approved, got Rejected", emphasis: "dim" }] },
];
