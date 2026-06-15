// NEGATIVE FIXTURE — intentionally ILLEGAL. Proves the layer gate is live.
//
// `domain/**` MUST NOT import `react`. The dependency-cruiser `no-react-in-domain`
// rule MUST flag this import. Excluded from the main cruise + tsconfig + eslint;
// it is exercised only by the negative-fixture test, which asserts the violation
// is reported. Do NOT "fix" this file — its illegality is the assertion.
import { useState } from "react";

export const leak = useState;
