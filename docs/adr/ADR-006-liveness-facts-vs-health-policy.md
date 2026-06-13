# ADR-006: Supervision liveness-facts vs engine health-policy

- **Status:** Accepted (decided in Phase 0; **realized in Phase 1**)
- **Source of truth:** [`health-policy` spec](../../openspec/specs/health-policy/spec.md)
- **Related specs:** [`agent-observation`](../../openspec/specs/agent-observation/spec.md),
  [`agent-supervision`](../../openspec/specs/agent-supervision/spec.md)
- **Supplements:** [high-level plan §7](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
v1's stale/blocked/unanswered leaks came from entangling raw observation with domain judgment.

## Decision
Split cleanly: the **supervisor emits raw typed `LivenessFact`s** (`OutputDelta`, `AwaitingInput`,
`TurnDone`, `PaneDead`, `Heartbeat`) and **never names a domain-health state**; the **engine's
`HealthPolicy` folds those facts + per-project timeouts + an injected clock** into `RunState`
transitions and self-healing effects (Working/Idle/Awaiting → Stalled → respawn-in-worktree → Dead;
Capacity is a throttle, not a failure). The engine is a pure fold, exhaustively testable without I/O.

**Phase-1 realization (direct cutover):** the Phase-0 `EngineEvent::RunStateObserved` input — by which
the supervisor passed a domain `RunState` — is **removed**. The only supervisor input is
`EngineEvent::Liveness { run, fact, now_ms }`; `RunState` is the engine's *output* only. Vocabulary
triple: `CommandKind::Halt` (user) → `EngineCommand::Reap` → `EventKind::AgentReaped`; auto-respawn is
`EngineCommand::Respawn` → `EventKind::AgentRespawned` (never a user command). The
zero-problematic-state invariant is proven by tests that induce each failure mode (hung/zombie/
stalled/orphaned/unanswered) in real tmux and drive it to a defined exit under virtualized time.

## Realization (the domain-signal sibling — M1)
The liveness boundary held when the **domain-signal channel** landed
([`agent-domain-signals` spec](../../openspec/specs/agent-domain-signals/spec.md)): agent *intent*
(worker signals, reviewer verdicts) rides the same structured substrate as liveness but is a
**distinct content stream with its own single observer** — a marker line is never a liveness
observation and vice versa, and a capture-only harness yields **no** domain signal (nothing is
fabricated from a screen scrape; the agent stays on this liveness fail-safe-to-human path — a
silent reviewer surfaces through the Stalled/Dead net, never an auto-approval).

## Realization (restart continuity — the orchestration rebuild beside the liveness one)
The deployed `daemon-resilience` rebuilt **liveness** (the agents) at boot; `add-restart-and-resume-
continuity` extends the same boot slot to rebuild the **orchestration work** (goal phases, dispatch
waves, review rounds, withheld gates, the conditions mirror). The rebuild is **hydration from the
durable system of record** (authoritative columns + open conditions + M2's withheld-gate/goal-round
records + `run_binding` incl. the new `role`), **never** a replay of the activity log through the live
fold — so the engine stays a pure fold (hydration is data at the edge). The boot order is *migrate →
integrity → rebuild-read → hydrate-orchestration (config seed → hydrate → fleet reconcile) → resume
supervision/signals → one `EvaluateReady` per project*: **nothing consumes an agent signal before the
fold can receive it** (the deployed boot dropped a re-read verdict into the empty default fold). The
fleet reconcile makes a second launch onto live work **unrepresentable** (a live bound run restores its
entity's posture); crash windows are surfaced, not dropped (a claimed-but-unapplied verdict →
ESCALATION; dispatched-but-unprovisioned → re-provision). A durable per-run signal cursor makes a
transcript re-read across a restart fold nothing. See the ADDED
[`daemon-resilience`](../../openspec/specs/daemon-resilience/spec.md) requirement "Boot rebuilds the
orchestration state and reconciles it with the live fleet".

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
