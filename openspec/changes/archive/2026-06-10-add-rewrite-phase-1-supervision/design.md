## Context

Phase 1 of the Orc greenfield rewrite — the agent-supervision substrate. Authoritative architecture:
`v2-specs/_planning/orc-rewrite-high-level-plan.md` §10 Phase 1, §5.2 (supervision), §7 (the split
liveness/health model); research notes `r-tmux-multiplexing.md`, `r-cc-claude-interactive.md`,
`r-test-pyramid.md`. It builds on the **deployed** Phase-0 foundation and must not duplicate it.

Phase-0 surfaces this change extends (real, in-tree):
- `AgentHost` trait (`daemon/api/src/server.rs:43`) — today `launch/capture/is_alive/reconcile`; api is
  effect-free and only talks to this port.
- `TmuxServer` (`daemon/supervisor/src/tmux.rs`) — private socket + holder, `remain-on-exit`, `@orc_*`
  identity cache, `list_panes`/`find_pane_by_run` reconcile, `capture_pane -p -J`, `send_text -l`,
  `send_enter` (separate), `pane_is_dead`.
- One-path `launch()` + `AgentLaunch` (`daemon/supervisor/src/launch.rs`) — real CLI and `fake-agent`
  share the exact spawn path.
- The pure fold (`daemon/engine/src/fold.rs`) — `FleetState`, `EngineEvent{AgentSpawned,
  RunStateObserved, AgentExited}`, `EngineCommand::Publish(EventKind)`; zero I/O.
- Domain (`protocol/src/domain/`) — `RunState{Idle,Working,Awaiting,Stalled,Dead}` (with
  `is_problematic()`), `Harness` (with `emits_structured_signals()` already splitting Claude/Fake from the
  rest), `AgentRole`, `EventKind`, `CommandKind`.

## Goals / Non-Goals

- **Goals:** real interactive supervision of every harness; a safe write path (incl. permission
  answering); the inverted observation model; the supervisor-facts → engine-health-policy split made
  real and self-healing; daemon resilience; and the **provable** zero-problematic-state invariant.
- **Non-Goals:** the state engine / projections / orchestration lifecycle / cost (Phases 2–3); condition
  emission + Inbox routing (a detected `Awaiting` becomes a routed `QUESTION` only in Phases 2/4); any UI
  (Phases 4–5); the product window/pane layout (Phase 4+ — Phase 1 keeps one session per agent).

## Decisions

- **The liveness/health split is the spine (ADR-006).** The supervisor emits a typed `LivenessFact`
  union (`OutputDelta`, `AwaitingInput`, `TurnDone`, `PaneDead{status}`, `Heartbeat`) and **never** names
  a domain-health state. The engine gains a `HealthPolicy` that folds `LivenessFact` + per-project
  timeouts + an injected `Clock` into `RunState` transitions and respawn/escalate effects. `EngineEvent`
  gains a `Liveness(LivenessFact)` input and the Phase-0 `RunStateObserved` input (the supervisor passing
  a domain `RunState`) is **removed** — direct cutover, not a parallel path. `EngineCommand` gains the
  engine-internal `Respawn`/`Reap` effects. Vocabulary: `CommandKind::Halt` (user) → `EngineCommand::Reap`
  → `EventKind::AgentReaped`; auto-respawn → `EngineCommand::Respawn` → `EventKind::AgentRespawned`
  (respawn is never a user command). The engine stays a pure fold with zero I/O; the `Clock` is injected
  so stall / restart / dead are tested under **virtualized time**, never real waits.
- **Observation is inverted (already half-encoded by `Harness::emits_structured_signals()`).** A typed
  `AgentObservation` union is satisfied per adapter from its richest source: Claude → hooks + transcript
  JSONL; capture-only harnesses → a durable `pipe-pane` log (opened at pane birth) + `capture_pane`
  normalized against spinner/counter regions + ready/awaiting/hung signatures. Output and pane-lifecycle
  events are consumed as a **lossless async stream via tmux control mode** (`%output`/pane-dead) with
  flow-control **backpressure** (`pause`/`refresh-client`); `capture_pane` is for signature matching, the
  `pipe-pane` log for gap recovery. When structured and capture signals disagree the **structured wins**,
  and a **hysteresis** dwell window prevents flapping. Screen-scraping is the documented fallback, never
  the substrate where structured data exists.
- **The write path is correctness-first.** Bracketed paste (`load-buffer` → `paste-buffer -p` → separate
  `send_enter`) only after a **prompt-ready** check (no sleeps); a **per-pane single-writer queue** (the
  human composer and the daemon share one PTY); a **write-intent journal + send→observed-consumption
  ack** so a crash mid-write neither drops nor duplicates a prompt. Permission/menu prompts are answered
  via a typed `answer → keystrokes` mapping, verified after the fact, and **fail safe to a human** —
  never a blind `Enter` that could select a destructive default.
- **Adapters are defined by orchestration needs, not Claude's surface**, and proven by one behavioral
  contract suite run against `fake-agent`. A published fidelity matrix records which signals each harness
  provides; the health model degrades honestly where they are weaker.
- **The `AgentHost` port grows, the api stays effect-free.** The port extends to the full contract
  (typed `AgentLaunch`; `send_prompt`; `answer_prompt`; `observe`; `respawn`; `reap`; richer
  `reconcile`); `TmuxAgentHost` implements it over the supervisor; the api crate gains no tmux/process
  deps.

## Decisions (resolved — architecture board, applying the Khorikov principle)

The two earlier "flagged decisions" proposed a fidelity tier (claude/fake full; the other three stubbed
with hand-authored detection + a fail-safe placeholder; real corpora later). Under the classicist
principle — real integrations, test behavior not assumptions — that is **withdrawn**: it would test our
*assumptions about* three harnesses rather than their *real* behavior.

- **`fake-agent` is a deterministic replay of behavior recorded from the real CLI** (the VCR/cassette
  pattern per `r-test-pyramid.md`), driven through the real tmux/PTY/process path — not a hand-authored
  mock. We never fake our own collaborators (tmux/git/SQLite/engine are real in every test); the only
  substitution is the agent CLI's nondeterministic, unmanaged LLM output, handled by record-from-real →
  replay → verify.
- **One uniform bar for every supported harness:** ready/awaiting/hung signatures and permission grammar
  are **recorded from the real CLI**; `fake-agent` replays them for fast deterministic CI; and a **gated,
  periodic real-CLI verification suite** per harness proves the adapter + `fake-agent` still match
  reality (drift guard). No tiers, no hand-authored stubs, no "fast-follow corpora."
- **Permission answering is uniform:** a supported harness answers via its real recorded grammar,
  verified after the fact; **fail-safe-to-human is the universal backstop** for genuinely novel/ambiguous
  prompts on every harness — never the strategy for a supported one.
- **A harness is in Phase 1's supported set only if its CLI is available to record + verify against.**
  Any harness that is not is explicitly **"not yet supported"** (added later to the same bar), never
  hand-faked.

**Supported set (resolved):** all four known harnesses — `claude`, `codex`, `gemini`, `opencode` — plus
the `fake` replay binary, each held to the uniform real bar (recorded-from-real cassettes + gated
real-CLI verification). The "not yet supported" clause governs only any future harness whose CLI is
unavailable to record/verify.

## Risks / Trade-offs

- **Risk:** capture-based detection flaps on spinners/counters → false idle/stall. *Mitigation:*
  normalization regions + content-hash diffing + signatures from a recorded golden-frame corpus; the
  `fake-agent` ticking-counter mode is a required test.
- **Risk:** auto-respawn loops on a permanently-broken agent. *Mitigation:* bounded respawn attempts →
  Dead + escalate; Dead is never auto-torn-down (worktree may hold uncommitted work).
- **Risk:** the human and daemon race on one PTY. *Mitigation:* the per-pane single-writer queue +
  write-intent journal are the load-bearing invariants; tested with concurrent writers.
- **Risk:** real-CLI nondeterminism + cost/latency in tests. *Handled the classicist way:* the contract,
  health, and write-path suites run fast and deterministically against `fake-agent` replaying real
  recordings; a **gated, periodic real-CLI verification suite per supported harness** runs the same
  behaviors against the actual CLI to catch drift (non-blocking on every commit, but a real gate, not a
  smoke afterthought).

## Migration Plan

Direct cutover, additive on Phase 0 — no v1 to migrate. New domain types are generated to TS via the
existing `ts-rs` pipeline; the drift + round-trip + `never`-default gates keep both sides in sync.

## Open Questions

- Supported harness set resolved: **all four** — claude, codex, gemini, opencode — plus `fake`, each held
  to the uniform real bar.
- Per-project timeout defaults (stall / restart / max-workers) — adopt the design spec
  (`v2-specs/Orc Design Specification.md`) §28/§21 examples — stall 15m, restart 30m, max-workers 3 — as
  defaults for now; final tuning is a config concern surfaced in Settings (Phase 5).
