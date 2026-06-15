## MODIFIED Requirements

### Requirement: Single source-of-truth domain model
The domain model SHALL remain the single source of truth from which the wire protocol is generated, now
carrying **ten condition kinds** with their payloads (the soft-budget `BudgetAlert` FYI kind is added — see
`condition-lifecycle`), with the wire types regenerated from it via `ts-rs` under the drift gate. Every other
invariant of this requirement is unchanged; only the condition-kind count moves 9 → 10 (with its companion
`*Tag` + `ALL` and the matching `AutoResolveTrigger`).

#### Scenario: The tenth condition kind is part of the source model
- **WHEN** the domain model and the generated wire types are inspected
- **THEN** `ConditionKind` carries ten kinds (including `BudgetAlert`) with a complete companion tag set, and
  the wire types are regenerated from the model with no drift

### Requirement: Data-driven conditions and phases
Conditions and lifecycle phases SHALL remain expressed as **data-driven descriptors**, not scattered
conditionals: the **ten conditions** SHALL each be a descriptor declaring its `needs_you`, routing, and
auto-resolve trigger, and the phases a descriptor list. `needs_you` (actionability) and **`routing`
(surface placement) SHALL be orthogonal typed axes** — `Routing` is a **three-variant enum
`Inbox | InboxNotice | Ambient`** declared per descriptor, with the single total invariant
`needs_you == Yes ⟹ routing == Inbox` (not a biconditional). Adding `BudgetAlert` SHALL be a new descriptor
(`needs_you = Fyi`, `routing = InboxNotice`, `BudgetAlertCleared` trigger) — a data addition, not a new code
branch — and the exhaustiveness tests over the descriptor table SHALL advance to ten.

#### Scenario: BudgetAlert is added as a descriptor, not a branch
- **WHEN** the soft budget alert is introduced
- **THEN** it appears as one more entry in the condition-descriptor table (declaring its needs-you/routing/
  auto-resolve), the exhaustive match over `ConditionKind` compiles with the tenth arm, and no bespoke
  conditional is added outside the descriptor model
