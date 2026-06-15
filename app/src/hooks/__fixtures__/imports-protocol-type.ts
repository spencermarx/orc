// LEGAL SEED FIXTURE — intentionally ALLOWED. Type-only imports of the wire
// vocabulary are permitted ANYWHERE (only *value* imports are gateway-exclusive),
// mirroring the production `ws-client.ts`/`useDaemon.ts`. The negative-fixture
// test asserts zero violations originate here.
import type { Seq } from "@orc/protocol";

export const seq: Seq | null = null;
