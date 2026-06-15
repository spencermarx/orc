// NEGATIVE FIXTURE — intentionally ILLEGAL. `view/**` is presentational; TanStack
// lives in `hooks/`. The `no-tanstack-in-view` rule MUST flag this. Excluded from
// the main cruise/tsc/eslint; exercised only by the negative-fixture test. Do NOT
// "fix" this file.
import { QueryClient } from "@tanstack/query-core";

export const leak = QueryClient;
