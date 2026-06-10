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

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
