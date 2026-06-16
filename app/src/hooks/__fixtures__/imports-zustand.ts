// NEGATIVE FIXTURE — intentionally ILLEGAL. Zustand is cut (ADR-019) — the gateway +
// the tiny `useSyncExternalStore` shell store are the only stores. The
// `no-zustand-anywhere` rule MUST flag this. (Zustand isn't installed; the rule matches
// the bare specifier so the gate is real regardless.) Excluded from the main
// cruise/tsc/eslint; exercised only by the negative-fixture test. Do NOT "fix" this file.
import { create } from "zustand";

export const leak = create;
