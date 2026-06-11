# Change: Wire the agent domain-signal channel (production + observation)

## Why

The orchestration fold (deployed 3a) **ingests** agent domain intent — a worker's `WorkerSignal`
(NeedsReview/Question/Blocked/Completed/Found), a reviewer's `ReviewVerdict`, a scout's findings — but
**no spec owns how an agent produces them or how an adapter observes them.** The deployed
`agent-observation` is **liveness-only** (`condition-lifecycle` even states "BLOCKED is not a liveness
fact"). On the live path, `EngineEvent::Reviewed{verdict}` is folded but **never produced** (`api/server.rs`
never builds it) — so a **review round cannot close end-to-end**. `fake-agent` emits a `worker_signal`
transcript line and the supervisor parses it (`observe_worker_signal`), but the channel is otherwise
unspecified: no agent-facing emission contract, no per-harness observation requirement, no capture-only
fallback, no reviewer-verdict or scout-findings production. This change owns the **domain-signal channel** —
the production/observation half of the supervised-worker protocol, a sibling to the liveness `agent-observation`.

## What Changes

- **ADD `agent-domain-signals`** —
  - a **domain-signal channel distinct from liveness**: an agent emits its `WorkerSignal` (incl. `Found` —
    discovery rides the worker channel, **no** separate scout-findings channel) and a reviewer **verdict**
    over a structured channel the supervisor observes (signatures **recorded from the real CLI**, like
    liveness). The marker schema is decided here: `worker_signal` (exists) + a new serializable
    `reviewer_verdict` **mapped to the engine-internal `ReviewVerdict`** (which stays off the wire);
  - the **agent-facing emission contract**: named role personas (engineer / reviewer + goal-review tier /
    scout) instruct the agent to emit its signal via the typed marker, with `fake-agent` emitting the
    **same** format — never parsed prose;
  - the **capture-only fallback**: no structured domain channel → **no** domain signal; the agent stays
    fail-safe-to-human (a silent reviewer's bead is surfaced, not hung in `Reviewing`; never a fabricated verdict);
  - **the agent-observed non-liveness inputs (`Worker`, `Reviewed`) each have a live producer** (closing the
    unwired `EngineEvent::Reviewed`; its `round` read from the authoritative `bead_review` column) — the
    other non-liveness inputs (`Merge`/`Rebased`/`BudgetExceeded`/`Resume`/`Approve`) are owned by their changes.

## Impact

- **New capability (spec):** `agent-domain-signals`.
- **Implementation:** `daemon/supervisor` (the domain-signal observation per harness — `observe_worker_signal`
  exists for workers; ADD the reviewer-verdict + scout-findings observation); `daemon/api/src/server.rs`
  (produce `EngineEvent::Reviewed`/`Worker`/scout-findings on the live path — the missing live producers);
  `harness/fake-agent` (emit **all** domain signals, not only worker); `personas/` (the emission contract);
  any new wire marker/`EventKind` carries its companion `*Tag` + `ALL` (`ts-rs` + drift gate). Tested via
  recorded-from-real cassettes + a gated real-CLI lane (the classicist bar).
- **Depends on:** deployed `agent-observation` (the liveness substrate it parallels) + `lifecycle-engine`/
  `review-loop` (the fold inputs it produces). **Out of scope:** rendering (Phase 4–5).
