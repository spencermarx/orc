## Context

Phase 3a — the orchestration core (the policy/logic over deployed Phase-2). Scope: high-level plan §10
Phase 3, §5.7 (control plane), §6, §7; design spec §15/§24/§25/§26; v1 semantics in `notes/v1-1-*` +
`v1-2-*`. Split from the single Phase-3 change per review decision (a); the co-planning board (3b) and
cost (3c) are siblings.

**Deployed surfaces it drives:** the engine pure fold (`daemon/engine/src/fold.rs` — `FleetState` +
`HealthPolicy`; `EngineEvent`/`EngineCommand`); the entity-lifecycle commands/events; the parametric
`WorkerSignal`/`SupervisorDirective` protocol (`supervised_worker.rs`); `DomainStatus::Reviewing{round}`
(the Phase-2 authoritative column); the Phase-2 git topology, work-tracking `ready`, and keyed condition
emit/resolve.

## Goals / Non-Goals

- **Goals:** reify the orchestration policy as a pure fold driving Phase-2 commands — the configurable
  lifecycle, dispatch, the review loop, gates + the safety net, the conflict-resolver, delivery, and the
  persona/NL-hook control plane.
- **Non-Goals:** the co-planning board (3b), cost (3c), ALL UI (Phase 4+). No surfaces — tests + `fake-agent`.

## Decisions

- **Orchestration is a pure fold; effects at the edges.** `(orchestration state, event) → (state',
  commands)`, zero I/O. Ingests `WorkerSignal`s + Phase-2 entity events + liveness; emits Phase-2 commands.
  The shell executes them.
- **Configurable phases-as-data (decision c — full scope).** The engine drives **any** configured rail by
  folding over phase data; the 8-phase rail is the default instance, **not** hard-coded. No per-phase
  branching is wired into the engine.
- **The review loop is the parametric protocol.** `NeedsReview` → the orchestrator (not the reviewer)
  judges → `ApproveReview` (ff-merge + `SetBeadStatus(Done)`) or `RequestChanges` (→ `Reviewing{round+1}`
  on the authoritative column); max rounds → `EmitCondition(ESCALATION)`. Dev review always-on; goal
  review opt-in.
- **Gates + the non-bypassable safety net** wrap the transitions: gates consult the per-project posture
  (YOLO auto / Interactive ask); the safety net is a single engine chokepoint that always escalates
  (blocked / max-rounds / unsettled conflict / out-of-scope / question), even under YOLO.
- **Conditions emitted by policy** at lifecycle moments (PLAN_REVIEW via 3b, GOAL_REVIEW, DELIVERY,
  ESCALATION, BLOCKED) through Phase-2 `EmitCondition`.
- **The control plane stays soft.** Personas are markdown (system-prompt); config NL-hooks are opaque
  strings the engine **routes, never parses**. Only the mechanics are typed code.

## Decisions (resolved with the user)

- **(a) Split — RESOLVED.** This change is the core; 3b (board) and 3c (cost) are siblings.
- **(c) Lifecycle — RESOLVED (full configurable phases-as-data).** Not the shortcut of a single hard-coded
  rail — the engine drives any configured rail; the 8-phase rail is the default.
- **(d) `WorkerSignal` carrier — RESOLVED by an architecture board (lead architect / lead backend eng /
  lead AI eng / Fowler), ratified by the user.** A `WorkerSignal` is worker-asserted **domain intent**,
  categorically distinct from the supervisor's **liveness** substrate (`AgentObservation`/`LivenessFact`,
  whose `arbitrate()`/`FidelityMatrix` are health-only — ADR-006's constitutional split). It therefore
  rides **its own first-class channel**, never the observation channel:
  - **Fold input:** `EngineEvent::Worker { run, signal, now_ms }` — a sibling of `Liveness`
    (engine-internal; clock stays data). The deployed liveness path is untouched. The two-tier recursion
    is carrier-neutral: the event is keyed by `run`, the tier derived from the run's inhabited entity via
    `supervised_worker_for` — no per-tier branch.
  - **Recording = consequences only, NOT the raw signal.** A `LivenessFact` is never recorded — only its
    consequence (`AgentRunStateChanged`) is; ADR-006 deleted `RunStateObserved` for exactly this reason.
    So a `WorkerSignal` is **not** echoed to the wire as a `WorkerSignalled` event (that would
    double-record content already carried by the folded consequence and re-pollute the output union with
    an untranslated input). The engine records only the folded **consequences** via the existing
    `EventKind`s (`ConditionEmitted` / `BeadStatusSet` / `BeadCreated` / …). Raw-utterance provenance, if
    ever needed, is an additive later decision under a real trigger (ADR-001), not a 3a default.
  - **`WorkerSignal::Found { kind: FoundKind, detail }`** (`FoundKind { OutOfScope, PlanIssue }`) is added
    to the existing ts-rs'd `WorkerSignal`, with a companion `WorkerSignalTag` + `tag()` + `ALL` (the new
    wire surface §9.1 calls for; round-trip + `never`-default gated).
- **(e) `EngineCommand` growth — RESOLVED (board, no dissent).** The fold emits Phase-2 effects by
  **reusing the deployed `CommandKind`** — `EngineCommand::Domain(CommandKind)` (executed by the shell
  through `Db::apply_command`, which already owns cycle-rejection, the authoritative `bead_review` column,
  and condition idempotency) + `EngineCommand::Git(GitOp)` (executed through the deployed
  `reconcilable_ff_merge`/`rebase`/`detect_conflict`). No parallel command union. The fold derives the
  idempotency key **deterministically** so a replay collapses to one effect; it performs **zero I/O**.
- **(f) `BudgetExceeded` — RESOLVED (board).** Modeled as its own fold input `EngineEvent::BudgetExceeded`
  (a cost-context event, 3c seam), **never** a `LivenessFact` variant (budget is neither pane-health nor
  harness-observable). It converges at the same single safety-net chokepoint as every other escalation.

## Risks / Trade-offs

- **Risk:** the orchestration fold balloons. *Mitigation:* small per-aggregate sub-folds (goal/bead/review)
  over typed events; table-driven policy tests.
- **Risk:** the safety net is bypassed by a YOLO path. *Mitigation:* one engine chokepoint with an
  exhaustive table-driven (posture × signal) test — it cannot be skipped.
- **Risk:** `WorkerSignal` ingestion is underspecified. *Mitigation:* a typed ingestion event from the
  supervisor's structured observation; tested with `fake-agent` emitting each signal.

## Migration Plan

Direct cutover, additive on Phase 0/1/2. New wire variants via `ts-rs`; drift + round-trip + `never`-default
gates hold.

## Open Questions

- ~~Whether `WorkerSignal` ingestion needs a new wire `EventKind` or rides the observation channel.~~
  **RESOLVED — decision (d) above.** It rides its own first-class fold input (`EngineEvent::Worker`),
  recording only folded consequences; no new wire `EventKind`, no observation-channel coupling.
