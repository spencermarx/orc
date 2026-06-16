// NEGATIVE FIXTURE — intentionally ILLEGAL. TanStack *Query* is cut (ADR-019) — only
// TanStack *Router* is permitted, and only at the composition root. The
// `no-tanstack-query-anywhere` rule MUST flag this. (Query isn't installed; the rule
// matches the bare specifier so the gate is real regardless.) Excluded from the main
// cruise/tsc/eslint; exercised only by the negative-fixture test. Do NOT "fix" this file.
import { QueryClient } from "@tanstack/react-query";

export const leak = QueryClient;
