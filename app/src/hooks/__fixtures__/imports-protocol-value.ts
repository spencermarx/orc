// NEGATIVE FIXTURE — intentionally ILLEGAL. `@orc/protocol` *values* may only be
// imported by `gateway/**`. This non-gateway module imports the protocol as a
// runtime namespace value (not `import type`), so `gateway-sole-protocol-value-importer`
// MUST flag it. (The protocol barrel is `export type *` today, so production code
// can't yet trigger this rule — this fixture proves the gate is live regardless.)
// Excluded from the main cruise/tsc/eslint; exercised only by the negative-fixture
// test. Do NOT "fix" this file.
import * as protocol from "@orc/protocol";

export const leak = protocol;
