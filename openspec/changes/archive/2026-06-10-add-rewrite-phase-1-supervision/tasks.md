# Tasks — Phase 1: Agent-supervision substrate

> Additive on the deployed Phase-0 foundation. §1 lands the new types (everything else depends on them);
> §2–§3 give adapters a testable target; §4–§6 build the supervision/observation/write surfaces on the
> port; §7 folds facts into health; §8 hardens resilience. Real collaborators throughout (real tmux/git/
> SQLite); **no sleeps** (`wait_until` + virtualized `Clock`); zero retries on L1–L3. After each cohesive
> unit, regenerate `ts-rs` so the drift gate stays green.

## 1. Domain + wire extensions (foundation for the rest)
- [x] 1.1 Add the `LivenessFact` union in `protocol/src/domain/` (`OutputDelta`, `AwaitingInput{kind}`, `TurnDone`, `PaneDead{status}`, `Heartbeat`) — raw supervisor facts, exhaustively tagged.
- [x] 1.2 Add the `AgentObservation` union (the typed observation each adapter yields) + the per-harness `FidelityMatrix` type.
- [x] 1.3 Extend `CommandKind` with the user-issued agent-control commands (`SendPrompt`, `AnswerPrompt`, `Halt`) and a typed real-agent `Launch` (superseding the skeleton `LaunchFakeAgent`); extend `EventKind` with the supervision facts (`AgentAwaitingInput`, `AgentRespawned`, `AgentReaped`). For EACH new variant, update its companion `CommandTag`/`EventTag` enum, the `tag()` match, **and the `ALL` array (incl. its hard-coded length)**; add round-trip + `never`-default coverage. (Respawn/Reap are engine effects, not commands — see §7.1.)
- [x] 1.4 Regenerate TS via `ts-rs`; drift + round-trip + `never`-default gates green for every new type (Rust and TS directions).

## 2. Record-from-real cassettes + fake-agent replay (test target)
- [x] 2.1 For each supported harness (claude, codex, gemini, opencode), **record real-CLI cassettes** (`.cast` transcripts + permission/menu grammars + ready/awaiting/hung frames) capturing its real observable behavior at the pane boundary. *(`record_real` + per-harness recipes; **all four real CLIs — claude, codex, gemini, opencode — recorded from their real CLIs in tmux** (trust-menu grammar + ready frame) and verified by the gated lane; `fake` recorded from its binary. opencode has no provider configured → recorded ready-only (its permission answering fails safe to a human). Working is detected by the activity watchdog, so no LLM API call is needed to record.)*
- [x] 2.2 `fake-agent` **replays** those cassettes deterministically — per-harness permission menus, a bracketed-paste-disabled mode, ticking-counter/spinner frames for churn tests, and the Claude profile's hooks + transcript JSONL.
- [x] 2.3 Stand up the **gated, periodic real-CLI verification lane** (per supported harness; non-blocking on every commit) that runs the same behaviors against the actual CLI and fails on drift from the cassettes. *(`real_cli_verification.rs`, `ORC_REAL_AGENT_SMOKE`; verifies by **signature presence** (robust to version-banner noise). Confirmed green against live claude/codex/opencode.)*

## 3. Harness adapter trait + contract suite
- [x] 3.1 Define the **orchestration-shaped adapter trait** (spawn argv, ready/awaiting/done signatures, permission grammar, observation source, cost telemetry) — shaped by orchestration needs, not Claude's surface. *(`HarnessAdapter` in `daemon/supervisor/src/adapter.rs`.)*
- [x] 3.2 Implement an adapter for every harness in the supported set — **claude, codex, gemini, opencode** — to the **uniform real bar** (interactive launch — e.g. claude `--session-id`/`--append-system-prompt`, **never `-p`** — with signatures + permission grammar sourced from the recorded cassettes and verified by the real-CLI lane). (A future harness whose CLI is unavailable to record/verify is marked not-yet-supported, never hand-faked.) *(All four adapters' argv grounded in the real `--help` (codex headless = `exec` subcommand, opencode = `run`, both never used). **All four — claude/codex/gemini/opencode — recorded + verified against their real CLIs**. Signatures/grammar from cassettes only.)*
- [x] 3.3 Author the **behavioral-contract suite** every adapter passes against `fake-agent`; publish the **per-harness fidelity matrix**. *(`adapter_contract.rs` — cassette-driven + degrades honestly (asserts the signals each cassette recorded; working via the watchdog); matrix = `fidelity_matrix()` + `docs/fidelity-matrix.md`.)*

## 4. agent-supervision (lifecycle + extended port + reaper)
- [x] 4.1 Extend `AgentLaunch` + `launch()` for interactive launch: worktree cwd, persona via system-prompt, minted session id where supported; the program/argv come from the adapter (§3). No `-p`. *(`AgentLaunch::interactive` + `spawn_pane -c <cwd>`; host mints a UUID session id where the adapter supports one.)*
- [x] 4.2 Extend the **`AgentHost` port** to the full contract (typed `AgentLaunch`; `send_prompt`; `answer_prompt`; `observe`; `respawn`; `reap`; richer `reconcile`); implement on `TmuxAgentHost`; keep the api crate effect-free. *(`observe`/`respawn` added; richer reconcile lands in §8.)*
- [x] 4.3 Implement the typed **pane lifecycle** (spawn→live→idle/awaiting→stalled→respawn→dead→reaped) + a **per-pane watchdog/heartbeat** (from `window_activity`/output deltas). *(`PaneLifecycle` is the supervisor's observable subset — Stalled/Respawn are the engine's words; `Watchdog` turns the activity epoch into OutputDelta/Heartbeat.)*
- [x] 4.4 Implement the **orphan/zombie reaper**: teardown leaves no pane or child process; prior-run orphans are detected and reconciled. Real-tmux tests.

## 5. agent-observation (drive-up)
- [x] 5.1 Open a durable **`pipe-pane` log at pane birth** (nothing lost while the daemon is down). *(`pipe_pane_to`; host opens it at birth; test recovers output beyond the viewport.)*
- [x] 5.2 Implement the **structured substrate** for Claude (hooks + transcript JSONL → `AgentObservation`). *(`observe_transcript`; host prefers it for structured harnesses; test proves transcript-derived, not screen-scraping.)*
- [x] 5.3 Implement the **capture fallback**: `capture_pane` + **normalization regions** (strip spinner/counter churn) + content-hash diffing + ready/awaiting/hung **signatures** from the corpus. *(`normalize`/`content_hash`; signatures from the recorded cassette via `classify_capture`.)*
- [x] 5.4 Each adapter yields the typed `AgentObservation` from its richest source; churn does not flap idle/working (fake-agent ticking-counter test).
- [x] 5.5 Consume output + pane-death/activity via the **control-mode `%output`/pane-dead async channel** (lossless), with flow-control **backpressure** (`pause`/`refresh-client`); `capture_pane` for signature matching, `pipe-pane` for gap recovery. *(`ControlClient`; handles `%output`/`%extended-output`/`%pause`/`%continue`; lossless-under-load test.)*
- [x] 5.6 **Signal precedence + hysteresis**: structured signal wins over capture (total exhaustive arbitration); require a configurable dwell window before a transition; a `fake-agent` flapping-input test proves no flap. *(`arbitrate` + `Hysteresis`; unit + real-frame flap tests.)*

## 6. agent-write-path (drive-down)
- [x] 6.1 **Readiness-gated bracketed paste**: `load-buffer -` (stdin) into a **per-pane named buffer** → `paste-buffer -p` → separate **submit key** (per-harness; default Enter/`C-m`), only after a prompt-ready check; no sleeps. Bracketed-paste-disabled harnesses deliver safely (no premature line-by-line submit). *(`deliver_prompt`; fake-agent is bracketed-paste-aware so the submit-separate guarantee is proven.)*
- [x] 6.2 **Per-pane single-writer queue** (daemon + human serialize on one PTY) + **distinct per-pane named buffers** so concurrent pastes to different panes never collide; same-pane and multi-pane concurrency tests. *(`WriteQueue` + `buffer_name`.)*
- [x] 6.3 **Write-intent journal + send→observed-consumption ack**; crash-mid-write replays exactly once (restart-idempotent). *(`orc_store` `write_intent` table + journal/ack/pending; wired into the api SendPrompt path; replay-once test.)*
- [x] 6.4 **Permission/question answering**: typed `answer → keystrokes` from each harness's **recorded** grammar, verified post-answer, **uniform across all four harnesses**; **fail-safe to human** (never a blind Enter) only for prompts outside the recorded grammar. *(`answer_prompt` → Verified/Unverified/FailSafe.)*

## 7. health-policy (facts → domain health)
- [x] 7.1 Wire `LivenessFact` into the engine: add `EngineEvent::Liveness(LivenessFact)` and **REMOVE `EngineEvent::RunStateObserved`** + its `fold()` arm (the supervisor-names-health path dies — direct cutover); add `EngineCommand::{Respawn, Reap}` as engine-internal effects. Vocabulary triple: `CommandKind::Halt` (user) → `EngineCommand::Reap` (effect) → `EventKind::AgentReaped` (fact); respawn is automatic from the stall fold → `EngineCommand::Respawn` → `EventKind::AgentRespawned`. *(`AgentExited` also gone — pane death is `Liveness(PaneDead)`; `HaltRequested` drives the triple.)*
- [x] 7.2 Implement the **`HealthPolicy` fold** (zero I/O, injected `Clock`): Working/Idle/Awaiting → **Stalled** (stall timeout) → **respawn-in-existing-worktree** (restart timeout) → **Dead** (bounded respawns exhausted; escalate, never auto-teardown); **Capacity** over the worker cap. *(`now_ms` passed as data keeps the fold pure; defaults stall 15m / restart 30m / cap 3.)*
- [x] 7.3 Supervisor emits **only** facts (assert it never produces a domain-health state). *(The `AgentHost::liveness` port returns `LivenessFact`; tests assert PaneDead/AwaitingInput/Heartbeat for live/awaiting/dead agents — never a `RunState`.)*
- [x] 7.4 **Zero-problematic-state proof**: `fake-agent` induces hung/zombie/stalled/orphaned/unanswered in **real tmux**; tests assert each is detected and resolved or escalated under virtualized time.

## 8. daemon-resilience
- [x] 8.1 Full boot sequence: migrate → **reconcile against the live tmux fleet** → **rebuild liveness from durable signals** (pipe-pane logs / pane metadata, never a fresh capture) → resume. *(`reconcile` returns `ReconciledAgent{run,pane,dead}` from pane metadata; `serve` rebuilds the registry + fleet, then `resume_after_boot`.)*
- [x] 8.2 Restart survival: every running agent re-discovered **exactly once**, observation resumes with no loss/dup. *(`resume_after_boot` spawns one observer per live agent; test asserts count == 1 + daemon-2 can drive the resumed agent.)*
- [x] 8.3 **Per-agent fault isolation**: one wedged/hung pane never stalls the daemon or other agents. *(independent per-agent tasks + fast tmux calls; real-tmux test.)*
- [x] 8.4 **Transcript-gap recovery**: output produced during downtime is recovered from the durable log on reconnect. *(the tmux-side `pipe-pane` log outlives the daemon; test recovers downtime output.)*

## 9. Validation
- [x] 9.1 `openspec validate add-rewrite-phase-1-supervision --strict` passes.
- [x] 9.2 `cargo fmt --check` + `clippy -D warnings` clean; all Rust + TS lanes + the wire-drift gate green. *(Phase-0's `LaunchFakeAgent` UI call was cut over to `Launch` — direct cutover into the app.)*
- [x] 9.3 Update/add ADRs touched by Phase 1 (ADR-006 health split — link the new specs) and record the per-harness fidelity matrix in `./docs/`. *(ADR-006 + ADR-013 repointed to the Phase-1 specs; `docs/fidelity-matrix.md` published.)*
