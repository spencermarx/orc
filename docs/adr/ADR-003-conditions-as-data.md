# ADR-003: Conditions as data-driven descriptors

- **Status:** **Accepted** — realized by M2 (gates-as-data) and extended by Phase 3b/3c
- **Source of truth:** [`domain-model` spec](../../openspec/specs/domain-model/spec.md)
- **Supplements:** [high-level plan §6](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The 9 conditions otherwise require ~7 coordinated edits across emitter, projection, and UI each time
one is added or changed.

## Decision
Express each condition as a **data-driven descriptor** carrying `{needs_you, auto_resolve_on, KIND
label, routing}`, consumed generically — adding a condition is a data change, not scattered branching.

## Realization (gates-as-data — `add-goal-review-gate`)
M2 extends the same discipline to **withheld gates**: the deployed per-gate booleans
(`awaiting_merge_approval`, `delivery_pending`) become one **`withheld (GateKind, EntityRef)`**
collection — `GateKind = Dispatch | Merge | GoalReview | Delivery` — each kind carrying its paired
user-facing `ConditionKind` **as data** (`GateKind::paired_condition`). Persisted through the
transactional seam as `WithholdGate`/`ReleaseGate` entity-commands + paired `GateWithheld`/
`GateReleased` activity events (the same emit↔resolve discipline as conditions), a withheld gate is a
**durable record** that survives a daemon restart, and the **generic** `Approve{on}` release resolves
the gate's paired condition via that descriptor's auto-resolve trigger (closing the deployed
open-`DELIVERY` leak). At most one withheld gate per entity is a schema invariant. See the ADDED
[`approval-and-safety`](../../openspec/specs/approval-and-safety/spec.md) requirement "Gates are data,
durable, with one release discipline".

## Extension (Phase 3b / 3c)
The data-driven discipline absorbs the last two backend changes with **no new machinery**:
- **3b** adds **`GateKind::Plan`** (`GATE_KINDS` → 5, `paired_condition(Plan) = PlanReview`) — the
  co-planning board's durable plan gate rides the same `withheld`/generic-`Approve` machinery (the
  approval merely carries the `plan_version` it releases). See [ADR-015](ADR-015-co-planning-board-state-machine.md).
- **3c** adds a typed **`ConditionCause`** — the wire/store projection of the engine's `SafetyTrigger`
  (the engine type never leaks into `protocol`), threaded through `Condition`/`EmitCondition`/the v7
  `condition.cause` column — so a condition records *why* it was raised (the budget circuit-breaker
  keys on `Escalation{cause:Budget}`). As of 3c `CONDITION_KINDS` stayed **9** — the cause is a
  separate typed projection, not a 10th kind. See [ADR-007](ADR-007-cost-bounded-context.md).

## Extension (Phase 4 — the 10th kind + routing as an orthogonal axis — `add-ui-read-projections`)
The data-driven descriptor absorbs the Phase-4 read-projection surface with two changes, both data,
not new branching (see the MODIFIED [`domain-model`](../../openspec/specs/domain-model/spec.md) and
[`condition-lifecycle`](../../openspec/specs/condition-lifecycle/spec.md) specs):
- **`CONDITION_KINDS` 9 → 10:** the soft budget alert becomes a real **`BudgetAlert`** descriptor
  (`needs_you = Fyi`, `cause = Budget`, the 10th `AutoResolveTrigger::BudgetAlertCleared`) — a
  non-pausing FYI condition, distinct from the pausing `Escalation{cause:Budget}` (the dispatch
  circuit-breaker keys only on `Escalation`). This supersedes the 3c "stayed 9" note above (the cause
  remains a projection; the *surfacing* of the soft alert is now its own kind).
- **`routing` becomes orthogonal to `needs_you`:** `Routing` is now a three-variant enum
  `Inbox | InboxNotice | Ambient` declared per descriptor, with the single total invariant
  `needs_you == Yes ⟹ routing == Inbox` (the deployed `Fyi ⇔ Ambient` biconditional is replaced). Only
  `BudgetAlert` declares `InboxNotice` (a non-pausing Inbox notice that never inflates the needs-you
  rollup); `Capacity`/`PlanInvalidated`/`GoalComplete` stay `Ambient`. The exhaustiveness tests advance
  to ten (`exactly_six_conditions_need_you` stays six — `BudgetAlert` is FYI). A known modeling smell
  (the `AutoResolveTrigger`-per-kind 1:1 pairing) is logged for a future consolidation, not refactored
  here.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
