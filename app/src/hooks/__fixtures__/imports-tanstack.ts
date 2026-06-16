// NEGATIVE FIXTURE — intentionally ILLEGAL. `hooks/**` is the gateway-bridge layer;
// the router (TanStack) is used ONLY at the shell/route composition root. The
// `no-tanstack-in-hooks` rule MUST flag this. Excluded from the main cruise/tsc/eslint;
// exercised only by the negative-fixture test. Do NOT "fix" this file.
import { useNavigate } from "@tanstack/react-router";

export const leak = useNavigate;
