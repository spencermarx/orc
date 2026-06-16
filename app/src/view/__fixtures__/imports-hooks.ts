// NEGATIVE FIXTURE — intentionally ILLEGAL. `view/**` is props-only chrome and MUST
// NOT call hooks (the composition root resolves hooks into props). The
// `no-hooks-in-view` rule MUST flag this. Excluded from the main cruise/tsc/eslint;
// exercised only by the negative-fixture test. Do NOT "fix" this file.
import { useViewport } from "../../hooks";

export const leak = useViewport;
