# ADR-006: Supervision liveness-facts vs engine health-policy

- **Status:** Accepted (decided in Phase 0)
- **Source of truth:** [`agent-test-harness` spec](../../openspec/changes/add-rewrite-phase-0-foundation/specs/agent-test-harness/spec.md)
- **Supplements:** [high-level plan §7](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
v1's stale/blocked/unanswered leaks came from entangling raw observation with domain judgment.

## Decision
Split cleanly: the **supervisor emits raw typed `LivenessFact`s** (it never says "Stalled"); the
**engine's `HealthPolicy` folds facts + per-project timeouts** into domain health. The engine is a
pure fold, exhaustively testable without I/O — Phase 0 ships its test scaffold.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
