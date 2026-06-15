# ADR-004: Parametric supervised-worker protocol

- **Status:** Accepted
- **Source of truth:** [`domain-model` spec](../../openspec/specs/domain-model/spec.md);
  driven at **both tiers** by the [`lifecycle-engine` spec](../../openspec/specs/lifecycle-engine/spec.md)
  (Phase 3a)
- **Supplements:** [high-level plan §6](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The engineer↔captain protocol and the captain↔project protocol are the same shape; duplicating them
invites shotgun surgery on every protocol change.

## Decision
Model the supervised-worker protocol **once** as a parametric definition and **instantiate it per
tier**, so a change applies to both tiers from a single source.

## Realization (Phase 3a)
The orchestration fold ingests a worker's `WorkerSignal` keyed only by the entity it inhabits and
derives the tier from that entity's kind (`Bead` → `EngineerUnderCaptain`, `Goal` →
`CaptainUnderProject`) — there is **no per-tier code path**. A captain signals its project orchestrator
through the identical review/escalation machinery a bead signals its captain (proven by
`lifecycle-engine`'s cross-tier scenario + the orchestration-fold tests).

## Realization (live execution path)
[`complete-live-execution-path`](../../openspec/changes/archive/2026-06-11-complete-live-execution-path/proposal.md) gave the protocol's decisions real effects: the
fold-emitted `Launch`/`SendPrompt` execute through **the one client launch path** (spawn →
`AgentSpawned` health-fold → run→entity binding → supervision — one function, two callers, never a
mirror), and the down-channel gained its wire producers — `Approve{on}` releases a withheld gate;
`ProvideAnswer` delivers the answer, resolves the open QUESTION/BLOCKED, and resumes the worker.
Both tiers now run against real, supervised tmux workers (proven by the `live_execution`
integration suite), not only in the pure fold.

## Realization (the domain-signal channel — M1)
The protocol's **production half** is owned by the
[`agent-domain-signals` spec](../../openspec/specs/agent-domain-signals/spec.md): every signal an
agent emits rides **one serde-tagged `DomainSignal` union** (`Worker(WorkerSignal) |
ReviewerVerdict(…)` — discovery rides the worker arm; no scout channel) whose serde shape **is**
the marker line recorded from the real Claude CLI, observed by **one** `observe_domain_signal`
parser. The previously-unproduced `EngineEvent::Reviewed` gained its live producer: the round is
**bound at reviewer spawn in the store** and joined at production (never the agent echoing one), a
stale-round verdict is dropped, one verdict per reviewer run holds durably across restarts, and the
verdict **consumes** its ephemeral reviewer (reaped via the existing Halt path). A full review loop
(`ChangesRequested → feedback → re-review → Approved → ff-merge`) closes end-to-end live — the M1
golden path runs headlessly on real tmux + git.

## Realization (the captain tier gains its live actor — `close-homeless-backend-gaps`)
The captain↔project tier finally has a **live inhabitant**. The decision recorded here: **the pure
fold IS the deterministic project/root orchestrator**, so there is **no `ProjectOrc`/`RootOrc` agent**
— the **Captain is the tier's only agent** (it performs the goal-level LLM judgment, notably
synthesizing the board's plan). The fold provisions a Captain per goal at the rail-start phase via the
one launch path (`Launch{inhabits=Goal}`, role `Captain`, the deployed `captain` persona), bound
through `run_binding.role`, counted against the per-project worker cap, and reaped/relaunched by
continuity's fleet rebuild like any run. The goal's authoritative `run` (the one `execute_delivery`
drives) is bound **by role** — `Captain` only — so a Scout/board-member/reviewer signal inhabiting the
**same** goal (all folded by the one parametric ingestion) never clobbers it. Closes the deployed
defect where the board had no one to synthesize and `execute_delivery` found `g.run = None`; proven by
the single-`CreateGoal` golden-path integration test (no hand-launched Captain).

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
