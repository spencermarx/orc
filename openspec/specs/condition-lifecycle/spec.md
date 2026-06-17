# condition-lifecycle Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-2-state-engine. Update Purpose after archive.
## Requirements
### Requirement: Condition emission and persistence
A condition SHALL be emitted onto an `EntityRef` and persisted with its kind, optional detail, an **open**
state, and its **resolution key** (its `AutoResolveTrigger` + its `on` entity). Routing (Inbox vs Ambient)
and the needs-you rollup SHALL derive **generically** from `ConditionKind::descriptor()` — no
per-condition branching.

#### Scenario: An emitted condition is persisted and routed by its descriptor
- **WHEN** a `Question` condition is emitted onto a bead
- **THEN** it is persisted open with its resolution key, routed to the Inbox, and counts toward "Needs
  you" — all derived from the descriptor

### Requirement: The resolution key binds emit to resolve
Each open condition SHALL carry a **resolution key** = `(AutoResolveTrigger, EntityRef)`. A resolve event
SHALL name that same key and resolve **exactly the open condition(s) matching it** — never a condition on
a different entity, never zero when one matches, never more than the matching set. The
`AutoResolveTrigger`s SHALL have corresponding appendable resolve events (so a trigger is representable on
the wire, not only as descriptor metadata).

#### Scenario: A trigger resolves only the matching open condition
- **WHEN** two `Question` conditions are open on two different beads (A and B), and an `AnswerProvided`
  resolve event keyed to bead A is appended
- **THEN** A's condition resolves and B's stays open

### Requirement: Auto-resolve clears the row idempotently
When a condition's bound resolve event (matched on its resolution key) is appended, the condition SHALL be
resolved: a `RESOLVED` log entry is written and the open row clears, **idempotent on the condition id** and
within one transaction. `RESOLVED` is a log entry, never a condition row or a filter.

#### Scenario: Re-delivering a trigger is a no-op
- **WHEN** the resolve event for an already-resolved condition is re-appended
- **THEN** nothing changes (the resolution is idempotent)

### Requirement: Read is not resolved
Marking a condition read SHALL remain distinct from resolving it, and **resolved conditions SHALL be
queryable** for the Inbox History tab: when a condition resolves (its resolution key clears the live row), the
resolved row is retained and returned by the `ConditionHistory{project}` query (see `read-projections`),
preserving the audit of what was raised and cleared (with its `cause` and resolution).

#### Scenario: Resolved conditions appear in History
- **WHEN** a condition is resolved
- **THEN** it leaves the live Inbox queue but remains retrievable via `ConditionHistory{project}` for the
  History tab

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

### Requirement: Liveness-derived QUESTION conditions, emitted once

A `QUESTION` condition SHALL be emitted **at most once per await** for a Phase-1 `AwaitingInput` liveness
fact whose `AwaitingKind` is `Question` (or `Unknown`, which fails safe to a human): on the **entity the
run inhabits** (resolved via the run→entity binding), only on the transition **into** Awaiting when no open
`QUESTION` already exists on that entity. The inhabited entity MAY be a **bead, a goal, or a project** — in
particular a **bare fleet run** (launched directly, inhabiting the system project, with no goal/bead) whose
binding resolves to `EntityRef::Project` SHALL likewise surface a `QUESTION` on that project, so the
headline "no agent left with an unanswered question" invariant holds for **every** run, orchestrated or
not (the mapping carries no entity-kind guard). A `Permission`/`Menu` await answered by the Phase-1 write
path SHALL emit **no** condition. The condition SHALL auto-resolve when the agent resumes (transitions out
of Awaiting) — for a project-inhabited run as for a bead-inhabited one. `BLOCKED` is **not** a liveness
fact — it is emitted via the general emission API by Phase-3 orchestration from a domain/work signal, not
mapped here.

#### Scenario: Repeated awaiting facts yield exactly one open QUESTION that clears on resume

- **WHEN** the supervisor reports `AwaitingInput{Question}` repeatedly for one engineer run
- **THEN** exactly one open `QUESTION` condition exists on that bead (no duplicates)
- **AND** when the agent resumes work (transitions out of Awaiting), that condition auto-resolves

#### Scenario: A bare fleet run's question surfaces on its project and clears on resume

- **WHEN** a bare fleet run (inhabiting the system project, no goal/bead) reports `AwaitingInput{Question}`
- **THEN** exactly one open `QUESTION` condition exists on that project, routed to the Inbox (needs-you)
- **AND** when the run resumes (transitions out of Awaiting), that condition auto-resolves — while a
  `Permission`/`Menu` await on the same bare run emits no condition

### Requirement: Capacity condition from the engine effect
The deployed `EngineCommand::Capacity` effect SHALL map mechanically to a `Capacity` condition (FYI,
ambient) — analogous to the liveness→QUESTION mapping — so a dispatch that hits the worker cap surfaces a
`Capacity` condition without Phase-3 policy.

#### Scenario: Hitting the worker cap emits a Capacity condition
- **WHEN** the engine emits an `EngineCommand::Capacity` effect (dispatch over the configured cap)
- **THEN** a `Capacity` condition is emitted (ambient/FYI), routed per its descriptor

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

