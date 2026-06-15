// NEGATIVE FIXTURE — intentionally ILLEGAL. Proves the layer gate is live.
//
// `view/**` MUST NOT import the gateway. The dependency-cruiser
// `no-gateway-in-view` rule MUST flag this import. Excluded from the main cruise
// + tsconfig + eslint; exercised only by the negative-fixture test. Do NOT "fix"
// this file — its illegality is the assertion.
import { GATEWAY_LAYER } from "../../gateway";

export const leak = GATEWAY_LAYER;
