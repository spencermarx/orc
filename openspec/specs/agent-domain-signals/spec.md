# agent-domain-signals Specification

## Purpose
The **production/observation half** of the supervised-worker protocol — the sibling of the
liveness-only `agent-observation`. It owns how an agent *emits* its domain intent (worker signals +
reviewer verdicts) over a structured channel and how the supervisor *observes* it as the
corresponding `EngineEvent`: one serde-tagged `DomainSignal` union whose shape is recorded from the
real CLI, one observer, the round-bound idempotent verdict producer that closes a review round live
(the deployed gap where `EngineEvent::Reviewed` was folded but never produced), the
capture-only fail-safe-to-human fallback, and the closed producer-owner table guaranteeing no fold
input is left unreachable.
## Requirements
### Requirement: A domain-signal channel distinct from liveness, as one typed union
An agent SHALL emit its **domain signals** over a structured channel observed **distinctly from** the
Phase-1 liveness channel, modeled as **one serde-tagged union** — `DomainSignal = Worker(WorkerSignal) |
ReviewerVerdict(…)` in `protocol` — observed by **one** `observe_domain_signal` parser dispatching on the
tag (no per-signal sibling pipelines; a future signal is one new union arm caught exhaustively
everywhere). `ReviewVerdict` becomes **serializable as the marker payload** (serializable ≠ on the WS
wire — it does not enter `EventKind`; no marker→internal mapping layer). Out-of-scope/plan-issue
**discovery rides `WorkerSignal::Found`** — not a separate scout channel. The supervisor SHALL deliver
each observed signal as the corresponding `EngineEvent` (`Worker` / `Reviewed`); per-harness observation
signatures SHALL be **recorded from the real CLI** (one uniform real bar), never hand-authored.

#### Scenario: One union, one observer; Found rides the worker arm
- **WHEN** an engineer emits `Worker(NeedsReview)` (or `Worker(Found)`) and, later, its reviewer emits a
  `ReviewerVerdict`
- **THEN** the one `observe_domain_signal` parser dispatches each arm and delivers `EngineEvent::Worker` /
  `EngineEvent::Reviewed` — distinct from any liveness fact, no separate scout channel, no mapping layer

### Requirement: The agent-facing emission contract names the role personas
Each role's launched control plane SHALL instruct the agent to **emit** its domain signal via the typed
marker, and `fake-agent` SHALL emit the **same recorded format**. The personas carrying the emission clause
SHALL be enumerated: the **engineer** (worker signals incl. `Found`), the **reviewer** and the
**goal-review supervisor tier** (the verdict arm — `Reviewed` drives both review tiers), and the **scout**
(`Found`). The emission mechanism is control plane and SHALL **never** be inferred by parsing prose.
(Boundary: `control-plane` owns *that* personas are layered + resolved; this capability owns the
*marker-emission clause within* them.)

#### Scenario: Each role emits its marker; fake-agent matches
- **WHEN** an engineer finishes work, a reviewer completes its review, or a scout finds out-of-scope work
- **THEN** each emits the typed marker its persona instructs, and `fake-agent` emits the same — the engine
  never guesses a signal from free text

### Requirement: Verdicts are round-bound and idempotent; superseded reviewers are reaped
The review channel SHALL be safe against staleness and re-delivery: (a) the **round is bound at reviewer
spawn, in the store** — the reviewer run's binding records the round it was launched to judge; the
`Reviewed` producer joins run → **bound round** (never the agent echoing a round, never recomputed), and
the fold SHALL **drop (and log) a verdict whose bound round ≠ the authoritative current round** (the
`bead_review` column); (b) **one verdict per reviewer run** — a uniqueness guarantee on the producing run
makes transcript re-reads across a restart idempotent by construction; (c) on `RequestChanges`, the
**superseded reviewer run is reaped** (zero-problematic-state — no leaked round-N reviewer emitting into
round N+1).

#### Scenario: A stale or replayed verdict cannot merge the wrong round
- **WHEN** a round-N reviewer's verdict arrives after the round has advanced to N+1 (or its transcript is
  re-read after a restart)
- **THEN** the stale verdict is dropped (bound round ≠ current) and the duplicate is ignored (one verdict
  per run), and the round-N reviewer was reaped at `RequestChanges`

### Requirement: Capture-only fallback never fabricates a verdict
A harness with **no** structured domain channel SHALL yield **no** domain signal; the agent stays
fail-safe-to-human on the Phase-1 liveness path, and the orchestrator SHALL **never** fabricate a
`WorkerSignal` or verdict. A **silent reviewer** (capture-only, no verdict) SHALL NOT leave its bead hung
in `Reviewing`: the orchestrator surfaces it for a human (via the deployed Stalled/Dead safety net or an
explicit await), never auto-approving. "Structured domain channel" is **harness-agnostic by definition**:
a recorded-from-real typed-marker stream on the durable pipe-pane log qualifies — so a non-Claude harness
can adopt the channel by recording, with no spec change.

#### Scenario: No structured channel routes to a human, never a guess
- **WHEN** a capture-only worker (or reviewer) reaches a point where a domain signal would be expected
- **THEN** no signal is produced, the run is surfaced to a human via the liveness/safety-net path, and no
  signal/verdict is fabricated (a silent reviewer's bead does not silently hang in `Reviewing`)

### Requirement: Every non-liveness fold input has a named owner
Each non-liveness `EngineEvent` the fold consumes SHALL have a named live-path producer **with an owner in
the corpus**: **`Worker`** and **`Reviewed`** are produced **here** (the supervisor/api observation seam —
closing the deployed gap where `Reviewed` was folded but never produced); `Approve`/`Resume` are produced
by `complete-live-execution-path` (the human wire commands); `Merge`/`Rebased` by its git execution;
`BudgetExceeded` by cost (3c). No folded input may be left unreachable end-to-end.

#### Scenario: A review round closes end-to-end
- **WHEN** a reviewer completes its review on the live path
- **THEN** its verdict is produced as `EngineEvent::Reviewed` (round from the spawn-bound record), folded to
  `ApproveReview`/`RequestChanges`, and the review round completes — every fold input traces to a named owner

