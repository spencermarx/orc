## Context

The deployed orchestration fold consumes non-liveness inputs (`EngineEvent::Worker{WorkerSignal}`,
`EngineEvent::Reviewed{ReviewVerdict}`, scout findings) and reacts correctly. But the corpus specs only the
**reaction**, never the **production/observation**: `agent-observation` (Phase 1) is liveness-only;
`daemon/supervisor/src/observation.rs::observe_worker_signal` parses a `{"type":"worker_signal",…}`
transcript line (and `fake-agent` emits it) — but there is **no requirement** governing this channel, no
reviewer-verdict producer, no scout-findings producer, and `api/server.rs` never builds `EngineEvent::Reviewed`.
A live review round therefore cannot close. This is the production half of the supervised-worker protocol.

## Goals / Non-Goals

- **Goals:** own the domain-signal channel end-to-end — its structure, per-harness observation, the
  agent-facing emission contract, the capture-only fallback, and the live producers for every non-liveness
  fold input.
- **Non-Goals:** the fold's reaction logic (deployed 3a); rendering (Phase 4–5).

## Decisions

- **A domain-signal channel parallel to liveness, on the same substrate.** Domain signals ride the same
  structured substrate as liveness (Claude transcript/hooks) but are **distinct content** observed by a
  distinct path. `observe_worker_signal` is the existing worker case; ADD reviewer-verdict + scout-findings
  observation alongside it. Liveness stays liveness-only (the `condition-lifecycle` boundary holds).
- **The agent-facing emission contract is control plane, not parsing.** Each role's persona + harness
  mechanism instructs the agent to **emit** its signal as a typed marker — Claude-first: the agent writes a
  structured transcript marker (via a hook or explicit persona instruction). `fake-agent` emits the **same**
  format so the headless lane is fully drivable. The engine never parses prose to infer a signal.
- **Classicist, one real bar.** The per-harness observation signatures are **recorded from the real CLI**
  (like the liveness signatures), replayed deterministically via `fake-agent`, and re-verified by a gated
  real-CLI lane — no hand-authored stubs, no fidelity tiers.
- **Capture-only fail-safe.** A harness with no structured domain channel yields **no** domain signal; the
  worker stays on the Phase-1 liveness fail-safe-to-human path (awaiting/idle surfaced for a human). The
  orchestrator never fabricates a `WorkerSignal`/`ReviewVerdict` — silence routes to a human, never a guess.
- **Every non-liveness fold input is reachable.** Enumerate the fold's non-liveness inputs (`Worker`,
  `Reviewed`, scout-findings) and require each to have a live producer at the supervisor/api seam — a
  standing guard against the `EngineEvent::Reviewed` class of unwired input.

## Risks / Trade-offs

- **Risk:** the real-CLI emission mechanism differs per harness (Claude hook vs an `/orc:*` convention vs a
  status file). *Mitigation:* the contract fixes the *behavior* (a typed marker on the structured channel);
  the per-harness mechanism is recorded-from-real and adapter-specific; `fake-agent` makes the headless
  target drivable today regardless.
- **Risk:** scope overlap with Phase-1 `agent-observation`. *Mitigation:* this is a **distinct** capability
  (domain vs liveness); it references but does not re-author the liveness channel.

## Migration Plan

Direct cutover, additive on Phase 1 + 3a. Any new wire marker/`EventKind` is generated via `ts-rs` with its
companion `*Tag` + `ALL`; drift/round-trip gates hold.

## Open Questions

- None blocking. The marker schema is **decided** (per-`type` transcript envelopes: `worker_signal`
  exists; a new serializable `reviewer_verdict` mapped to the engine-internal `ReviewVerdict`); scout
  discovery rides `WorkerSignal::Found` (no separate channel); the producer guard is scoped to the
  agent-observed inputs (`Worker`, `Reviewed`), the rest owned by their changes.
