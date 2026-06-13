# Tasks — Restart and resume continuity

> Audit-hardened: **hydrate, don't replay**; the rebuild runs **before** any signal is consumed; fleet
> reconciliation makes double-launch unrepresentable. **Depends on `add-goal-review-gate`** (the withheld-
> gate + goal-round records this rebuild consumes). Real collaborators, `wait_until`, no sleeps; direct
> cutover (the scalar client cursor is replaced).

## 1. Hydration (the rebuild)
- [x] 1.1 A **hydration entry** reconstructing the orchestration state from the durable record: authoritative columns (projects/goals/beads, bead + goal rounds, withheld gates, `merged_sha`, provision identity), open conditions, `run_binding` (+ `bound_round`/`verdict_produced`/**`role`** — new column, versioned-step migration), the reconciled `merge_intent` journal, re-resolved config. **Never** replay the activity log through the live fold. The fold stays pure (hydration is data at the edge).
- [x] 1.2 The **boot slot**: migrate → integrity → rebuild-read → **config seed → hydrate → fleet reconcile** → resume supervision/signal consumption → one `EvaluateReady` per project. **Nothing consumes an agent signal before the fold can receive it** (today a boot transcript re-read claims a verdict and drops it into the empty fold).
- [x] 1.3 **Fleet reconciliation**: every live rediscovered run bound to an entity restores its in-flight posture (engineer → dispatched/assigned, completing a crash-window-lost `BeadAssigned`; conflict-resolver/reviewer/captain via `run_binding.role`) — a second launch onto live work is unrepresentable.
- [x] 1.4 **Crash windows**: dispatched-but-unprovisioned (NULL provision identity) → re-provision or escalate; `verdict_produced=1` with no recorded outcome → **ESCALATION** (never silently dropped).

## 2. Per-(project, topic) WS resume
- [x] 2.1 Project scope on **`Subscribe` and `Snapshot`/`Delta`** (companion tags; `ts-rs` + drift/round-trip gates); one subscription per pair, each with its own `from`, honored against the durable cursor table; the subscribe handler's system-project hardcoding removed.
- [x] 2.2 Per-pair client cursor bookkeeping (the scalar `Hub::Client.cursor` replaced — direct cutover). The store-i64/wire-u32 `Seq` boundary is recorded in design.md.

## 3. Live tests
- [x] 3.1 Restart mid-dispatch / mid-review / mid-gate / **mid-provision** / **mid-delivery**, with a live engineer surviving the restart (no double-launch), a claimed-but-unapplied verdict (escalates), and **two projects** on both the rebuild and the resume sides.
- [x] 3.2 The **hydration == live-fold equivalence** property test (run live → snapshot the fold state → restart + hydrate → assert equality).
- [x] 3.3 A two-project client resumes both streams across reconnect AND across a daemon restart (no gap/dup; demuxable).

## 4. Validation
- [x] 4.1 `openspec validate add-restart-and-resume-continuity --strict`; `cargo fmt --check` + `clippy -D warnings`; full Rust + TS lanes; wire-drift + `no-v1-survivors` gates green; `migrations/CHANGELOG.md` (the `run_binding.role` step).
- [x] 4.2 Update **ADR-011** (sequence/resume — now per-(project,topic) end-to-end) and **ADR-006**-adjacent resilience notes → link the deployed deltas.
