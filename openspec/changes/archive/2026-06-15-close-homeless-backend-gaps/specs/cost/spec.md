## MODIFIED Requirements

### Requirement: Budget caps and the alert threshold (from the resolved BudgetConfig)
Budgets SHALL be read from the deployed resolved **`BudgetConfig`** slice (`workspace_monthly_cap_usd`
root-tier-only, `project_cap_usd`, `alert_threshold`): a **workspace monthly cap**; **per-project caps**
(the tighter applicable cap governs); and a **soft alert threshold** (% of a cap → an **Inbox notice
without pausing**, distinct from the hard cap). `BudgetConfig` is config data the shell passes to cost as a
**slice** (it lives outside the engine's `OrchestrationConfig`); to keep cost's `protocol`-only footprint,
`BudgetConfig` is defined in `protocol` (or passed in as plain data) — never an `orc-api`→cost dependency.

The **workspace monthly cap SHALL be evaluated over a wall-clock window**: the workspace spend compared
against `workspace_monthly_cap_usd` is the spend **since the start of the current UTC calendar month**, not
all-time. Cost SHALL obtain wall-clock time from the **store's injected `Clock`** (the same `Clock` the
store already owns — threaded into the cost context as data, preserving cost's no-ambient-time discipline;
**not** the uptime-relative `at_ms` carried on telemetry). The month-start instant is `Clock::now`'s UTC
calendar-month floor, supplied as the `since_ms` lower bound to the deployed `workspace_spend_usd(since_ms)`
query. Per-project caps remain all-spend within the project's life (unchanged).

#### Scenario: The workspace cap counts only the current month
- **WHEN** a workspace accrued spend last month and a little this month, and the cap is the monthly cap
- **THEN** only spend since the current UTC month-start is compared against `workspace_monthly_cap_usd`
  (prior-month spend does not count), with the month-start derived from the store's `Clock`

#### Scenario: The alert threshold notifies; caps enforce by scope
- **WHEN** spend crosses the alert threshold (e.g. 80% of a cap)
- **THEN** an Inbox notice is raised and agents keep running (no pause)
- **AND** a per-project cap and the workspace monthly cap each enforce independently, the tighter governing

### Requirement: The budget un-pause is autonomous, driven by cost re-evaluation
The budget `ESCALATION` SHALL be resolved when cost re-evaluates spend against the (possibly new-month /
raised) cap and finds it under — cost emits a **`BudgetCleared`** fact the engine folds to
`ResolveCondition` of that budget escalation. The un-pause SHALL NOT require a human `Approve` (that path
is for human-judgment gates).

Re-evaluation SHALL have a **time-driven trigger in addition to spend-driven**: because a monthly-window
roll lowers effective spend with **no new telemetry**, cost SHALL re-evaluate open budget escalations on a
**low-frequency wall-clock tick** (reusing the deployed api watchdog `interval` cadence — no new runtime
primitive). On each tick, for every scope (`Project|Workspace`) holding an **open budget escalation**, cost
recomputes spend over the current window (per-project all-spend; workspace current-month via the `Clock`)
against the resolved cap and emits `BudgetCleared` when it is under — so a **month roll or a raised cap
un-pauses an idle fleet** without waiting for the next spend event. The tick SHALL be idempotent (no
`BudgetCleared` when no escalation is open or spend is still over).

#### Scenario: A new month un-pauses an idle fleet with no new spend
- **WHEN** a workspace budget escalation is open at month-end and the daemon sits idle (no new telemetry)
  across the UTC month boundary
- **THEN** the next re-evaluation tick recomputes current-month spend (now ~0) under the cap and emits
  `BudgetCleared`, the engine resolves the budget `ESCALATION`, and dispatch resumes — with no human
  `Approve` and no new spend event

#### Scenario: Spend dropping under the cap resumes dispatch
- **WHEN** a budget escalation is open and cost re-evaluation finds spend now under the cap (e.g. a new
  monthly window)
- **THEN** cost emits `BudgetCleared`, the engine resolves the budget `ESCALATION`, and dispatch resumes —
  without any human `Approve`
