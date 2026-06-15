// NEGATIVE FIXTURE — intentionally ILLEGAL. `view/**` may import domain *types*
// only, never domain *logic* (values). This imports a domain VALUE, so
// `view-imports-domain-types-only` MUST flag it (its type-only sibling,
// `imports-domain-type.ts`, must pass). Excluded from the main cruise/tsc/eslint;
// exercised only by the negative-fixture test. Do NOT "fix" this file.
import { domainValueSeed } from "../../domain/__fixtures__/value-seed";

export const leak = domainValueSeed;
