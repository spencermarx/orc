# Architecture Decision Records

**OpenSpec capability specs are the canonical decision record (the single source of truth).** This
register is *supplementary*: each ADR is a titled, status-bearing stub that adds narrative/context
and **links to** the authoritative spec(s) encoding the decision — it never restates them as a
competing source.

| ADR | Title | Status | Source of truth |
|-----|-------|--------|-----------------|
| [001](ADR-001-cqrs-lite-vs-event-sourcing.md) | CQRS-lite vs full event sourcing | Proposed | store capability (Phase 2) |
| [002](ADR-002-work-tracking-sqlite-vs-dolt.md) | Work-tracking in SQLite vs Dolt | Proposed | store capability (Phase 2) |
| [003](ADR-003-conditions-as-data.md) | Conditions as data-driven descriptors | Proposed | `domain-model` |
| [004](ADR-004-parametric-supervised-worker.md) | Parametric supervised-worker protocol | **Accepted** | `domain-model` → `lifecycle-engine` (Phase 3a, both tiers) |
| [005](ADR-005-lifecycle-phases-as-data.md) | Lifecycle phases as data | **Accepted** | `domain-model` → `lifecycle-engine` (Phase 3a, generic rail) |
| [006](ADR-006-liveness-facts-vs-health-policy.md) | Supervision liveness-facts vs engine health-policy | **Accepted** | `agent-test-harness` |
| [007](ADR-007-cost-bounded-context.md) | Cost as a bounded context | Proposed | cost capability (Phase 3) |
| [008](ADR-008-anti-slop-typed-primitives.md) | Anti-slop as enforceable typed primitives | Proposed | design system (Phase 4) |
| [009](ADR-009-shared-core-two-shells.md) | Shared core + two responsive shells | Proposed | shell (Phase 4) |
| [010](ADR-010-backend-language-rust.md) | Backend language = Rust | **Accepted** | `workspace-foundation` |
| [011](ADR-011-wire-resume-monotonic-sequence.md) | Wire reconnect/resume + monotonic sequence | **Accepted** | `wire-protocol` |
| [012](ADR-012-layered-react-storybook-first.md) | Layered React + Storybook-first | Proposed | app (Phase 4) |
| [013](ADR-013-per-harness-strategies-tmux-lifecycle.md) | Per-harness state strategies + tmux lifecycle | **Accepted** | `agent-test-harness` |
| [014](ADR-014-direct-cutover-no-v1-survivors.md) | Direct-cutover + no-v1-survivors gate | **Accepted** | `clean-slate-cutover` |

Phase 0 has flipped ADR-006, ADR-010, ADR-011, ADR-013, and ADR-014 from *Proposed* to **Accepted** —
their specs are implemented and verified (see the change `tasks.md` §7).
