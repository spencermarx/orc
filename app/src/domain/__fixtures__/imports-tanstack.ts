// NEGATIVE FIXTURE — intentionally ILLEGAL. `domain/**` is headless pure-TS and
// MUST NOT import TanStack. The `no-tanstack-in-domain` rule MUST flag this.
// (TanStack isn't installed yet; the rule matches the bare specifier so the gate
// is real before the dependency exists.) Excluded from the main cruise/tsc/eslint;
// exercised only by the negative-fixture test. Do NOT "fix" this file.
import { QueryClient } from "@tanstack/query-core";

export const leak = QueryClient;
