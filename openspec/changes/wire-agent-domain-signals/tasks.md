# Tasks — Wire the agent domain-signal channel

> Closes the production/observation half of the supervised-worker protocol. Board-corrected: ONE
> `DomainSignal` union + one observer (no sibling pipelines, no mapping layer); verdicts round-bound at
> spawn + one-per-run; a spike FIRST proves the real-CLI emission mechanism before the suite is built on
> it. Classicist: recorded from the real CLI, replayed via `fake-agent`, gated real-CLI verification; no
> sleeps. The fold's reaction logic is deployed (3a) and unchanged.

## 0. Spike — prove the real-CLI emission mechanism (FIRST)
- [ ] 0.1 Record **one real Claude reviewer cassette** proving the typed marker actually reaches the structured substrate (hook vs persona-instructed write — whatever the recording shows works); **freeze the marker schema from the recording**; align `fake-agent`'s Claude profile to the recorded shape. The suite is built only on the proven shape.

## 1. The DomainSignal union (schema decided here)
- [ ] 1.1 One serde-tagged **`DomainSignal = Worker(WorkerSignal) | ReviewerVerdict(…)`** in `protocol`; `ReviewVerdict` serializable as the marker payload (NOT on the WS wire — no `EventKind` entry; the mapping layer is deleted); `Found` rides the `Worker` arm (no scout channel). Companion `*Tag` + `ALL` where wire-crossing; `ts-rs` + drift.

## 2. One observer, per-harness recorded
- [ ] 2.1 **One `observe_domain_signal`** parser dispatching on the union tag (subsumes `observe_worker_signal`; direct cutover — no sibling per-signal observers); signatures recorded from the real CLI (§0).
- [ ] 2.2 Liveness stays liveness-only (the deployed boundary); domain signals are a separate path.

## 3. The emission contract (named personas)
- [ ] 3.1 Add the marker-emission clause to the **engineer**, **reviewer** + **goal-review supervisor tier**, and **scout** personas (the concrete §0 marker, not prose).
- [ ] 3.2 `fake-agent` emits both union arms in the recorded format; the headless lane drives a closing review round.

## 4. Round-bound, idempotent verdict production
- [ ] 4.1 **Bind the round at reviewer spawn** (the reviewer run's binding records its round); the `Reviewed` producer joins run → bound round; the fold **drops + logs** a verdict whose bound round ≠ the authoritative `bead_review` round.
- [ ] 4.2 **One verdict per reviewer run** (uniqueness on the producing run) — transcript re-reads across restart are idempotent by construction.
- [ ] 4.3 On `RequestChanges`, **reap the superseded reviewer** (no leaked round-N reviewer).
- [ ] 4.4 Produce `EngineEvent::Worker` (exists) + **`EngineEvent::Reviewed`** on the live seam; test a review round **closes end-to-end** (incl. the stale-verdict drop + the restart re-read).

## 5. Capture-only fallback
- [ ] 5.1 No structured channel → no signal; fail-safe-to-human; a **silent reviewer** does not hang its bead in `Reviewing` (surfaced via Stalled/Dead/await); never fabricate. "Structured channel" admits a recorded typed-marker stream on the pipe-pane log (the harness-agnostic extension point). Test both.

## 6. Validation
- [ ] 6.1 Recorded-from-real cassettes + the gated real-CLI lane; `ts-rs` regen; drift/round-trip/`never`-default gates green.
- [ ] 6.2 `openspec validate wire-agent-domain-signals --strict`; `cargo fmt --check` + `clippy -D warnings`; all lanes + gates green.
