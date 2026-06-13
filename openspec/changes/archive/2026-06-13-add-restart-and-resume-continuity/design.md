## Context

Re-homes two M1 deferrals; audited (the solo first draft had Major-gaps — every finding folded in below).
Boot today: `OrchestrationState::default()`; supervision + signal consumption resume immediately, so a
boot transcript re-read **claims a verdict durably and drops it into the empty fold**. The wire today:
`Subscribe`/`Snapshot`/`Delta` carry no project scope; the subscribe handler hardcodes the system project;
`Hub::Client.cursor` is a single scalar across pairs.

## Goals / Non-Goals

- **Goals:** a mid-goal daemon restart continues the goal (nothing stranded, nothing double-applied);
  reconnect/restart-safe per-`(project, topic)` WS resume.
- **Non-Goals:** creating gate/round durability (M2 owns those records); board-state persistence (3b's
  recovery = re-enter Plan); UI.

## Decisions (audit-settled)

- **Hydrate, don't replay.** The rebuild reconstructs the orchestration state from the **durable system of
  record** — the authoritative columns (projects/goals/beads, `bead_review.round`, M2's goal-round +
  withheld-gate records, `merged_sha`, provision identity), open `condition` rows, `run_binding` (incl.
  `bound_round`, `verdict_produced`, the new `role`), the reconciled `merge_intent` journal, and each
  project's re-resolved config. **Replaying the activity log through the live fold is rejected**: the
  deployed `activity()` arms re-emit live commands (provisioning on `GoalCreated`, launches/briefs on
  `GoalPhaseSet`/`BeadAssigned`, `EvaluateReady` on `BeadStatusSet`) under fresh idempotency keys the
  seam/claim/reconcile dedupe cannot absorb — and costs O(full-history) per boot under keep-all retention.
  The log remains the audit/WS-delta record; the fold stays pure (hydration is data at the edge).
- **The boot slot.** migrate-write → integrity → rebuild-read → **hydrate-orchestration** (config seed →
  hydrate → fleet reconcile) → reconcile (merge intents already handled before hydrate reads `merged_sha`)
  → resume supervision/signals → one explicit `EvaluateReady` per project. Nothing consumes an agent
  signal before the fold can receive it.
- **Fleet reconciliation (no double-launch).** Before any `EvaluateReady`: every live rediscovered run
  bound (`run_binding`) to an entity restores that entity's in-flight posture — a bead with a live bound
  engineer is dispatched/assigned (completing a `BeadAssigned` lost to the spawn/assign two-transaction
  crash window); a live conflict-resolver/reviewer/captain restores its posture via the new
  **`run_binding.role`** column (the fold ignores `AgentSpawned`; role was previously only in pane
  metadata + logged events). A second launch onto live work is unrepresentable in the rebuilt state.
- **Crash-window semantics.** Dispatched-but-unprovisioned work (NULL provision identity) → re-emit
  provisioning (the primitives tolerate re-entry) or escalate. A reviewer run with `verdict_produced=1`
  but **no recorded outcome** (still `Reviewing`, no merge intent, no escalation, not `Building`) → an
  ESCALATION, never silently dropped (the claim is durable but its outcome commits separately — the
  rebuild detects the window rather than pretending it can't happen). The `Approve`-recorded-but-merge-
  not-executed window is covered by the deployed merge reconcile (intent precedes the git op).
- **The wire carrier.** Project scope on `Subscribe` **and** `Snapshot`/`Delta` (a client cannot demux two
  projects' independent sequence spaces otherwise); one subscription per `(project, topic)` pair, each
  carrying its own `from`; honored against the deployed `topic_cursor` table; `Hub::Client`'s scalar
  cursor becomes per-pair (direct cutover). The persisted `Seq` is i64 in the store while the wire `Seq`
  is `u32` — the boundary cast is acceptable for v1 (4B deltas per pair) and recorded here; widening the
  wire `Seq` is a deliberate future wire change, not an accident to discover.
- **3b's recovery contract.** Board deliberation state is **not** rebuilt: a restart mid-deliberation
  re-enters Plan and re-deliberates (bounded, always-terminating — cheap and correct). Stated so 3b never
  assumes continuity it doesn't have.

## Risks / Trade-offs

- **Risk:** hydration drifts from fold semantics (two ways to construct state). *Mitigation:* a
  rebuild==live equivalence test — run a scenario live, snapshot the fold state; restart + hydrate;
  assert equality (the rebuild analog of read-projections' rebuild==incremental).
- **Risk:** M2 coupling. *Mitigation:* explicit depends-on; the gate/round records are M2's, consumed here.

## Migration Plan

One versioned-step migration adds `run_binding.role`; wire carriers regenerate via `ts-rs` under the
drift/round-trip/`never`-default gates; the scalar client cursor is replaced (no compat shim).

## Open Questions

- None blocking. (Mechanism, boot slot, reconciliation rules, claim-window handling, carrier shape, Seq
  width, and the 3b recovery contract are all decided above.)
