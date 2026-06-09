# ADR-013: Per-harness state strategies + tmux lifecycle/reaper

- **Status:** Accepted (decided in Phase 0)
- **Source of truth:** [`agent-test-harness` spec](../../openspec/changes/add-rewrite-phase-0-foundation/specs/agent-test-harness/spec.md)
- **Supplements:** [high-level plan §7](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
No session may ever be silently hung, zombie, stalled, orphaned, or unanswered — the product's reason
to exist.

## Decision
Each harness gets a **Strategy** implementing observation + lifecycle from its richest channel; a
typed **tmux pane lifecycle** with watchdog/heartbeat + orphan/zombie reaping keeps every process in a
known state. Phase 0 makes this provable: `fake-agent` induces each failure mode and tests detect it.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
