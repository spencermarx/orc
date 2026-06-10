# Change: Orchestration core (Phase 3a)

## Why

Phase 3a is the **orchestration core** — the typed **pure-fold** policy that drives the deployed Phase-2
data APIs and turns the fleet-health fold into a real orchestrator. It reifies the logic v1 encoded in
markdown into the engine: the **configurable** phase lifecycle, dispatch, the bounded review loop,
approval gates + the **non-bypassable** safety net, the conflict-resolver, delivery, and the persona/
NL-hook control plane. The engine stays a pure fold; all effects happen at the edges by executing emitted
commands. Headless (no UI — Phases 4–5), exercised via tests + `fake-agent`.

*(Phase 3 was split per review decision (a). The co-planning **Architecture Board** is `add-rewrite-
phase-3b-co-planning-board`; **cost** is `add-rewrite-phase-3c-cost`. 3a is the foundation; 3b plugs into
the lifecycle's Plan phase; 3c subscribes to events.)*

## What Changes

Seven new capabilities (all **ADDED** — policy over the deployed data APIs; no deployed spec changes
behavior):

- **ADD `lifecycle-engine`** — the orchestration **pure fold** + a **configurable, data-driven phase
  lifecycle** (the engine drives any configured rail; the 8-phase rail is the default, not a hard-coded
  ceiling; decision (c) — full scope, no per-phase hard-wiring).
- **ADD `dispatch`** — assign Phase-2 `ready` beads via `Launch{inhabits=bead}` under the worker cap (→
  Capacity) + the assignment-brief NL hook.
- **ADD `review-loop`** — dev (always-on) + goal (opt-in) review judged by the **orchestrator** via the
  deployed `WorkerSignal`/`SupervisorDirective` protocol; the authoritative round counter bounds rounds;
  max → escalate; approved → ff-merge.
- **ADD `approval-and-safety`** — the binary gates (ask/auto) + the per-project posture
  (YOLO/Interactive) + per-goal planning involvement; and the **non-bypassable** hard safety net.
- **ADD `conflict-resolver`** — spawn a resolver agent on a Phase-2 ff-merge conflict; escalate only if
  unsettled.
- **ADD `delivery`** — configured pipeline vs manual branch-presentation; never merge to main unasked.
- **ADD `control-plane`** — persona **markdown** layered onto launches + config **NL-hooks routed, never
  parsed**.

## Impact

- **New capabilities (specs):** `lifecycle-engine`, `dispatch`, `review-loop`, `approval-and-safety`,
  `conflict-resolver`, `delivery`, `control-plane`.
- **Extended implementation (under existing requirements — no deployed spec MODIFIED):** the engine fold
  (`daemon/engine` — the **orchestration fold** extends `FleetState`/`EngineEvent`/`EngineCommand` with
  goal/bead/review/lifecycle state, ingesting `WorkerSignal`s + entity events and emitting Phase-2
  commands (+ `SendPrompt` for the review/answer down-channel); drives **both** supervision tiers from the
  parametric protocol; stays pure/zero-I/O — the shell executes). New wire variants — a `WorkerSignal`
  ingestion event, a `WorkerSignal::Found{OutOfScope|PlanIssue}` discovery variant, and a `BudgetExceeded`
  ingestion fact (the seam to 3c) — each with companion `*Tag` + `ALL` (`ts-rs` + drift gate); `personas/`
  (markdown, resolved `{project}/.orc/{role}.md` > default, additive); the config schema (NL-hook fields,
  routed not parsed).
- **Sequencing:** 3a is the foundation. **3b** (co-planning board) plugs into the lifecycle's Plan phase;
  **3c** (cost) subscribes to entity/agent events. Both depend on 3a's orchestration fold.
- **Out of scope:** the co-planning Architecture Board (3b), cost (3c), and ALL UI/rendering (Phases 4–5).
