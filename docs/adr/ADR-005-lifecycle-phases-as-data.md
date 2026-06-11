# ADR-005: Lifecycle phases as data

- **Status:** Accepted
- **Source of truth:** [`domain-model` spec](../../openspec/specs/domain-model/spec.md);
  driven generically by the [`lifecycle-engine` spec](../../openspec/specs/lifecycle-engine/spec.md)
  (Phase 3a)
- **Supplements:** [high-level plan §6](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The design spec calls the 8-phase lifecycle rail "configurable," even though v1 instantiates one
default list.

## Decision
Represent the 8 lifecycle phases as a **configurable data structure**, so adjusting the rail is a data
change rather than edits scattered across the codebase.

## Realization (Phase 3a)
Each phase carries its action as **data** (the `PhaseAction` descriptor: launch-on-entry role, dispatch
trigger, raised condition, involve-me moment, worktree-hook routing). The orchestration fold advances a
goal by reading the descriptor — **no per-phase branching**. The canonical eight-phase rail is one
composition; a project may omit/reorder the known phases and the engine drives it unchanged (proven by
`lifecycle-engine`'s default-rail + custom-rail scenarios).

[`complete-live-execution-path`](../../openspec/changes/archive/2026-06-11-complete-live-execution-path/proposal.md) put the descriptors' actions on the **live** path:
Dispatch provisions the bead's worktree off the goal branch and spawns a real engineer in it through
the one launch path, and the Plan/Deliver involve gates consult the **per-goal involve overrides**
carried on `GoalCreated` before the project config default.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
