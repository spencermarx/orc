// LEGAL SEED FIXTURE — intentionally ALLOWED. The mirror of the negative cases:
// `view/**` MAY import domain *types* (type-only). The layer gate MUST NOT flag
// this. The negative-fixture test asserts zero violations originate here.
import type { ColorToken } from "../../domain";

export const token: ColorToken = "--color-live";
