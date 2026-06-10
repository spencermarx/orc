# ADR-013: Per-harness state strategies + tmux lifecycle/reaper

- **Status:** Accepted (decided in Phase 0; **realized in Phase 1**)
- **Source of truth:** [`harness-adapters` spec](../../openspec/specs/harness-adapters/spec.md)
- **Related specs:** [`agent-supervision`](../../openspec/specs/agent-supervision/spec.md),
  [`agent-observation`](../../openspec/specs/agent-observation/spec.md),
  [`agent-write-path`](../../openspec/specs/agent-write-path/spec.md)
- **Supplements:** [high-level plan §7](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
No session may ever be silently hung, zombie, stalled, orphaned, or unanswered — the product's reason
to exist.

## Decision
Each harness is driven through **one orchestration-shaped adapter trait** (spawn argv, observation
source, ready/awaiting/working signatures, permission grammar, cost source) — defined by what
orchestration needs, not any one harness's surface. A typed **tmux pane lifecycle** with a
watchdog/heartbeat + an orphan/zombie reaper keeps every process in a known state. The signatures and
permission grammar are **recorded from the real CLI** (cassettes) and replayed by `fake-agent`, held
to one uniform bar with a gated real-CLI verification lane; a harness whose CLI cannot be recorded is
**not yet supported**, never hand-stubbed (see the per-harness fidelity matrix in
[`docs/fidelity-matrix.md`](../fidelity-matrix.md)). Phase 1 makes this provable: `fake-agent` induces
each failure mode in real tmux and tests detect + resolve/escalate each.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
