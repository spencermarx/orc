// NEGATIVE FIXTURE — intentionally ILLEGAL. The layer graph is one-way
// (gateway → domain), so `domain/**` MUST NOT import the gateway. The
// `no-gateway-in-domain` rule MUST flag this. Excluded from the main
// cruise/tsc/eslint; exercised only by the negative-fixture test. Do NOT "fix".
import { GATEWAY_LAYER } from "../../gateway";

export const leak = GATEWAY_LAYER;
