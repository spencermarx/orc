# Change: Restart and resume continuity (every project)

## Why

Two M1 deferrals that are "reliability is the product" items, both required **before 3b** (long-running
deliberations make mid-flight interruption routine):

1. **A daemon restart loses the orchestration state.** Boot constructs `OrchestrationState::default()` —
   the deployed `daemon-resilience` rebuild covers **liveness only** (the *agents*); the *work* (goal
   phases in flight, dispatch waves, review rounds, withheld gates, conditions mirror) is in-memory with
   no rebuild path. A mid-goal restart strands the goal. Worse, the audit found supervision resumes
   **before** any rebuild could run: the boot transcript re-read **durably claims a reviewer verdict and
   then drops it into the empty fold** — the verdict is permanently consumed and lost.
2. **WS resume works for the system project only.** The deployed `wire-protocol` resume requirement is
   satisfied only for the hardcoded system project: `Subscribe`/`Snapshot`/`Delta` carry **no project
   scope** at all, so a two-project client cannot even demux the interleaved sequence spaces. This is an
   unfinished deployed requirement (the durable per-`(project, topic)` cursor table and the per-pair
   fan-out watermark already exist) — completed here as a **MODIFIED** sharpening of that requirement.

The audit also settled the **mechanism**: the rebuild is **hydration from the durable system of record**,
NOT a replay of the activity log through the live fold — replay re-emits effects (double launches/briefs/
provisioning, a re-incremented authoritative review round) under fresh idempotency keys that the deployed
dedupe cannot absorb, and costs O(full-history) at every boot forever.

## What Changes

- **`daemon-resilience`** — ADD: **boot rebuilds the orchestration state and reconciles it with the live
  fleet**, in the boot slot **before supervision/signal consumption resumes**: hydrate from the
  authoritative write-model columns + open conditions + `run_binding` (incl. `bound_round`/
  `verdict_produced` + a new **`role`** column) + the reconciled `merge_intent` journal + each project's
  re-resolved config + **the durable gate/round records `add-goal-review-gate` creates**; then reconcile
  against the rediscovered tmux fleet (a live bound run restores its entity's in-flight posture — **never
  a second launch onto live work**); re-emit provisioning for dispatched-but-unprovisioned work; surface a
  claimed-but-outcome-absent verdict as an ESCALATION (never silently dropped); only then `EvaluateReady`
  per project and resume signal consumption.
- **`wire-protocol`** — MODIFIED: **"Subscriptions with monotonic resume" becomes per-project**: project
  scope is carried on `Subscribe` **and** `Snapshot`/`Delta` (one subscription per `(project, topic)`
  pair, each with its own `from`), honored against the deployed durable cursor table — a reconnecting
  client resumes **every** project's stream with no loss or duplication, including across a daemon
  restart. The single-scalar per-client cursor bookkeeping is replaced per-pair (direct cutover).

## Impact

- **Deployed specs:** `daemon-resilience` (ADDED), `wire-protocol` (MODIFIED — the resume requirement is
  sharpened, not duplicated).
- **Implementation:** `daemon/api`/`daemon/orcd` (the boot slot: migrate → integrity → rebuild-read →
  **hydrate-orchestration (config seed + hydrate + fleet reconcile)** → reconcile → resume; the
  per-`(project,topic)` subscribe path; the per-pair client cursor); `daemon/engine` (a hydration entry —
  the fold stays pure, hydration is data at the edge); `daemon/store` (**`run_binding.role`** via a
  versioned-step migration — needed to rebuild the conflict-resolver/reviewer postures; the earlier "no
  schema change" claim is withdrawn); `protocol/src/wire/` (project scope on the
  Subscribe/Snapshot/Delta carriers; companion tags; `ts-rs` + drift gates; the `Seq` width note in
  design.md).
- **Depends on `add-goal-review-gate` (M2)** — the withheld-gate record and the durable goal-review round
  this rebuild consumes are created there (the prior "parallel-safe, disjoint surfaces" claim was wrong:
  M2 also deletes the very booleans a parallel rebuild would have read). Sequencing: **M2 → this change →
  3b** (3b's recovery contract: a restart during deliberation **re-enters Plan and re-deliberates** — the
  board's bounded protocol makes re-running cheap and correct; stated here so 3b doesn't assume state
  continuity never modeled). SHOULD precede 3c (boot budget evaluation reads the rebuilt state).
- **Out of scope:** UI (Phase 4–5); creating gate/round durability (M2's); board-state persistence (none —
  re-enter Plan is the contract).
