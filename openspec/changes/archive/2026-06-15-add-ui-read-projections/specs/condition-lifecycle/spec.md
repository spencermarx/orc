## ADDED Requirements

### Requirement: A non-pausing BudgetAlert FYI condition with its own auto-resolve trigger
The condition set SHALL gain a **`BudgetAlert`** kind (`CONDITION_KINDS` 9 → 10; the companion `domain-model`
delta carries the count) for the soft budget alert: it is **FYI** (`needs_you = false`), **non-pausing** (it
is NOT an ESCALATION — the dispatch circuit-breaker keys only on `Escalation{cause: Budget}`, so a
`BudgetAlert` never pauses), and it carries **`cause = Budget`**. Because every condition resolves via a typed
`AutoResolveTrigger` bound by resolution key, this change SHALL add a matching **10th `AutoResolveTrigger`
(`BudgetAlertCleared`)** and the corresponding **`ConditionDescriptor` arm** for `BudgetAlert`, and SHALL
update the deployed exhaustiveness/descriptor tests that assert the counts (`there_are_exactly_nine_conditions`
→ ten, `exactly_six_conditions_need_you` stays six since `BudgetAlert` is FYI, `CONDITION_KINDS.len() == 9` →
10).

The alert SHALL be **emitted at most once while open** (an `open_exists`-guarded emit on the budget
re-evaluation tick, never re-raised every tick) and SHALL be **resolved whenever the scope is NOT in the
alerting band** — i.e. the re-evaluation pass emits `ResolveCondition{BudgetAlertCleared}` when spend is
**`Within`** (dropped below the threshold / cap raised / month rolled) **OR `Exceeded`** (climbed past the
hard cap, where the pausing `Escalation` takes over). Resolving on `Exceeded`-as-well-as-`Within` is required
so a hard-cap crossing does not **strand** an open `BudgetAlert`. The two budget conditions never collide on
resolution: they carry different `auto_resolve_on` triggers (`BudgetAlertCleared` vs `EscalationHandled`).

#### Scenario: BudgetAlert surfaces once, then auto-resolves on drop or on escalation
- **WHEN** spend crosses the soft threshold below the hard cap (then later either drops back under it, or
  climbs past the hard cap)
- **THEN** exactly one `BudgetAlert` is emitted (FYI, non-pausing, `cause = Budget`), dispatch is never
  paused by it, and the re-evaluation pass resolves it via `BudgetAlertCleared` on the next non-alerting tick
  — including when spend escalates past the cap (the alert clears and the pausing `Escalation` takes over)

## MODIFIED Requirements

### Requirement: The Inbox queue projection
The Inbox queue projection SHALL surface live conditions to the operator, carrying each condition's typed
**`cause`** — which requires the projection to persist `cause` (the deployed `inbox` projection table has no
`cause` column and the projection drops it to `None`): this change SHALL add a `cause` column to the `inbox`
projection and **bump `INBOX_VERSION`** so the projection rebuilds from the log (the `cause` is present on the
`ConditionEmitted` events, so rebuild-equals-incremental holds).

Routing SHALL be modeled as an axis **orthogonal to `needs_you`**, not derived from it: `Routing` becomes a
**three-variant enum `Inbox | InboxNotice | Ambient`**, declared **per condition descriptor**. The one
**total invariant** is `needs_you == Yes ⟹ routing == Inbox` (an actionable condition must be in the
actionable surface); FYI conditions declare their routing freely (`InboxNotice` or `Ambient`). The deployed
biconditional routing test (`needs_you ⇔ Inbox`, `Fyi ⇔ Ambient`) is **replaced** by this one-directional
invariant plus a per-descriptor routing-table exhaustiveness test. The Inbox projection admits
`routing ∈ {Inbox, InboxNotice}` (the filter widens from `Routing::Inbox` only), while the **`needs_you`
rollup stays keyed on `needs_you`** (so an `InboxNotice` never inflates the needs-you count). `BudgetAlert`
declares `(Fyi, InboxNotice)`; `Capacity`/`PlanInvalidated`/`GoalComplete` keep `Ambient`.

#### Scenario: An FYI budget notice appears in the Inbox without inflating needs-you
- **WHEN** a `BudgetAlert` (FYI, `InboxNotice`) and an `Escalation{cause: Budget}` (needs you, `Inbox`) are
  both live
- **THEN** both appear in the Inbox carrying `cause = Budget`, the `BudgetAlert` renders in the FYI-notice
  section and does **not** increment the needs-you count, and the `Escalation` renders in the needs-you
  section and does

#### Scenario: Ambient FYI conditions stay ambient
- **WHEN** a `Capacity` or `PlanInvalidated` FYI condition is live
- **THEN** it routes to its node badge (`Ambient`), not the Inbox — routing is per-descriptor, and only
  `BudgetAlert` among FYI kinds declares `InboxNotice` (the routing-table test pins this)

### Requirement: Read is not resolved
Marking a condition read SHALL remain distinct from resolving it, and **resolved conditions SHALL be
queryable** for the Inbox History tab: when a condition resolves (its resolution key clears the live row), the
resolved row is retained and returned by the `ConditionHistory{project}` query (see `read-projections`),
preserving the audit of what was raised and cleared (with its `cause` and resolution).

#### Scenario: Resolved conditions appear in History
- **WHEN** a condition is resolved
- **THEN** it leaves the live Inbox queue but remains retrievable via `ConditionHistory{project}` for the
  History tab
