# Change: Agent-supervision substrate (Phase 1)

## Why

Phase 1 is the highest-risk slice of the rewrite and the one that justifies the whole architecture: it is
where the **v1 failure mode — stale / blocked / dead / unanswered agents — is eliminated**. It turns the
Phase-0 walking-skeleton stubs into the real supervision contract: launch agents as long-lived
**interactive** tmux sessions (never `claude -p`), drive them safely, observe them through each harness's
richest signal, and fold raw liveness facts into self-healing domain health — so no supervised session is
ever silently wedged. It builds directly on the deployed Phase-0 foundation (`AgentHost` port,
`TmuxServer`, the pure engine fold, and the `RunState`/`Harness`/`AgentRole` domain).

## What Changes

Six new capabilities (all **ADDED** — they extend the foundation; no Phase-0 spec changes behavior):

- **ADD `agent-supervision`** — interactive per-harness launch (no `-p`; worktree cwd; persona via
  system-prompt; minted session id where supported), the typed pane lifecycle, a per-pane
  watchdog/heartbeat, the orphan/zombie reaper, and the **extended `AgentHost` port** (full supervision
  contract; api stays effect-free).
- **ADD `harness-adapters`** — one **orchestration-shaped adapter trait** (spawn argv, ready/awaiting/done
  signatures, permission grammar, observation source, cost telemetry), a **behavioral-contract suite**
  every adapter passes against `fake-agent`, and a published **per-harness fidelity matrix**.
- **ADD `agent-write-path`** — readiness-gated **bracketed-paste** prompt delivery, a **per-pane
  single-writer queue** (daemon + human share the PTY), a **write-intent journal + consumption ack**
  (restart-idempotent), and **typed permission/question answering** that fails safe to a human (never a
  blind Enter).
- **ADD `agent-observation`** — a typed **`AgentObservation`** union satisfied per harness from its
  richest source (Claude: hooks + transcript JSONL; others: durable `pipe-pane` + normalized capture +
  ready/awaiting/hung signatures), opened at pane birth, immune to spinner/counter churn.
- **ADD `health-policy`** — the supervisor emits raw typed **`LivenessFact`s only**; the engine's
  **`HealthPolicy`** (pure fold, zero I/O) folds facts + per-project timeouts into domain health
  (→ Stalled → auto-respawn-in-worktree → Dead; Capacity), proving the **zero-problematic-state
  invariant** under virtualized time.
- **ADD `daemon-resilience`** — the full boot sequence (migrate → reconcile against the live fleet →
  rebuild liveness from durable signals → resume), per-agent fault isolation, transcript-gap recovery,
  and restart write-idempotency.

## Impact

- **New capabilities (specs):** `agent-supervision`, `harness-adapters`, `agent-write-path`,
  `agent-observation`, `health-policy`, `daemon-resilience` (the last **extends** the deployed
  `walking-skeleton` boot/reconcile with durable-log liveness rebuild, fault isolation, and transcript-gap
  recovery — it does not re-introduce it).
- **Modified capability (spec):** `agent-test-harness` — the `fake-agent` requirement is updated to add
  **cassette replay** of real-CLI recordings alongside its scripted control (reconciling the Phase-0
  scripted definition with Phase-1's recorded-from-real fidelity).
- **Extended implementation (under existing Phase-0 requirements):** the `AgentHost` port
  (`daemon/api/src/server.rs`) and `TmuxAgentHost` (`daemon/orcd`); `TmuxServer` (`daemon/supervisor`); the
  engine fold (`daemon/engine/src/fold.rs` — gains an `EngineEvent::Liveness(LivenessFact)` input,
  **removes the Phase-0 `RunStateObserved` input** (supervisor-names-health — direct cutover), and adds
  the `HealthPolicy` + `EngineCommand::{Respawn, Reap}`); the protocol domain (`protocol/src/domain/` —
  adds `LivenessFact`, `AgentObservation`, new `CommandKind` (`SendPrompt`/`AnswerPrompt`/`Halt`/`Launch`)
  + `EventKind` variants, each with its companion `*Tag` + `ALL` array, generated to TS via the existing
  `ts-rs` + drift gate).
- **Resolved (architecture board, Khorikov principle):** one **uniform** fidelity bar for every supported
  harness — ready/awaiting/hung signatures + permission grammar **recorded from the real CLI**,
  `fake-agent` replays the recordings for deterministic CI, and a **gated, periodic real-CLI verification
  suite** per harness guards against drift. No fidelity tiers, no hand-authored stubs, no "fast-follow
  corpora." Fail-safe-to-human is the universal backstop for novel prompts, not a per-harness strategy.
  **Supported set:** all four known harnesses — claude, codex, gemini, opencode — plus `fake`. See `design.md`.
- **Out of scope (later phases):** the state engine, projections, orchestration lifecycle, and cost
  (Phases 2–3); turning a detected `Awaiting`/block into a routed `QUESTION`/`BLOCKED` **condition** in
  the Inbox (Phases 2/4); all UI surfaces (Phases 4–5). Phase 1 detects and safely handles liveness; it
  does not yet route conditions or render anything.
