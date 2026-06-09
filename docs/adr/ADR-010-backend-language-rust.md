# ADR-010: Backend language = Rust

- **Status:** Accepted (decided in Phase 0)
- **Source of truth:** [`workspace-foundation` spec](../../openspec/changes/add-rewrite-phase-0-foundation/specs/workspace-foundation/spec.md)
- **Supplements:** [high-level plan §5.6](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The typing mandate (discriminated unions, exhaustive matching, illegal states unrepresentable) and
long-lived PTY/process supervision dominate the backend language choice.

## Decision
**Rust** (tokio + axum + rusqlite single-writer actor + portable-pty fallback + ts-rs). Rust enums
make illegal health/condition transitions compile errors; portable-pty is best-in-class. The all-TS
and Go alternatives are recorded here for provenance. Chosen on merits, with zero weight given to the
discarded prior Rust attempt.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
