// The BF-3 idempotence precondition, pinned (S-4). The cold seed's `(topic, seq)` dedup
// only works while the seeded tail FITS inside the bounded ring — if `WAR_LOG_SEED_LIMIT`
// approached `WAR_LOG_CAPACITY`, a seed row could be sliced out before a live overlap
// arrives (or vice-versa) and the dedup membership set would no longer see it. The two
// constants live in two files (`gateway.ts` / `fold.ts`) and are separately tuned; this
// test fails the build if a future tuning change breaks the invariant they jointly assume.

import { describe, expect, it } from "vitest";

import { WAR_LOG_CAPACITY, WAR_LOG_SEED_LIMIT } from "../domain";

describe("War-Log bounds invariant (BF-3)", () => {
  it("the cold-seed limit fits comfortably inside the ring (≤ half the capacity)", () => {
    // Half-capacity headroom guarantees the seeded tail + a live burst both coexist in the
    // ring, so the `(topic, seq)` membership stays complete across the cold/live overlap.
    expect(WAR_LOG_SEED_LIMIT).toBeLessThanOrEqual(WAR_LOG_CAPACITY / 2);
  });
});
