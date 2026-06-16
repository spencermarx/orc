// LEGAL SEED FIXTURE — intentionally ALLOWED. The mirror of the negative cases:
// `view/**` MAY import domain *types* (type-only). The layer gate MUST NOT flag
// this. The negative-fixture test asserts zero violations originate here.
import type { ColorRole } from "../../domain";

export const role: ColorRole = "live";
