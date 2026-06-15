# cost Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-3c-cost. Update Purpose after archive.
## Requirements
### Requirement: Telemetry ingest with an honest availability union
Cost SHALL be ingested into per-run **cost + token** figures, with availability typed as a
**`Known | Estimated | Unavailable`** union — never a `$0` or nullable float. A non-telemetry harness
yields `Unavailable`; a derived figure is flagged `Estimated`; only a real telemetry figure is `Known`
(the deployed `CostSource::{Transcript, Unavailable}` + `HarnessAdapter::cost_source()` already classify
this — cost consumes it, does not re-declare it). Both the dollar figure **and** the token counts SHALL be
retained through ingest and rollup (so a downstream $/tokens unit selection is a pure read). The live
aggregate SHALL update on an **honest bounded cadence** (~10s) sourced from real telemetry, never
per-token interpolation.

#### Scenario: Each availability arm is honest
- **WHEN** a run completes on a harness with no telemetry / an estimate / real telemetry
- **THEN** its availability is `Unavailable` (never `$0`) / `Estimated` (flagged) / `Known` respectively;
  both cost and tokens are retained; the live aggregate advances on the bounded cadence

### Requirement: Cost rides the deployed observation channel as a typed fact
A new typed **`CostObserved{run, tokens, cost, source}`** fact SHALL be classified off the harness's
structured substrate by the supervisor on the **deployed `observe_domain_signal` channel** (the same
per-run substrate + `run_signal_cursor` that carries `DomainSignal` today — Claude's cost is read from the
transcript JSONL the supervisor already opens). **Cost subscribes to typed facts only** and SHALL NOT open
a harness file itself (no second per-harness reader; harness-agnosticism holds). `CostObserved` is net-new
(no such type is deployed); it rides the existing channel rather than a new bus.

#### Scenario: Cost consumes the typed fact, not the transcript
- **WHEN** a Claude run emits usage
- **THEN** the supervisor classifies a `CostObserved` fact on the observation channel and cost ingests it
  (attributing + rolling up), never reading the transcript itself; a no-telemetry harness yields no fact → `Unavailable`

### Requirement: Persisted, restart-idempotent rollups along the entity hierarchy
Cost SHALL roll up along the deployed FK chain **Run → Bead → Goal → Project → Workspace** (`RunId` is the
cost-table leaf; the chain terminates at **Workspace**, the monthly-cap level) in **persisted cost tables**
added by a **contiguous `v6 → v7` versioned-step migration** (the `target_version()`/migrate assertions
advance with it; `migrations/CHANGELOG.md` entry). Restart-idempotency SHALL **compose with the deployed
per-run signal cursor** (`run_signal_cursor`) — cost ingest advances/honors that existing cursor for its
consumption position (not a second bespoke cursor); a **per-turn unique constraint** on the cost rows is
the backstop. (The "projected" alternative is struck: cost facts are not in the activity log, and the
log's total order is per-project, so a deterministic cross-project workspace rollup has nothing to fold
over.)

#### Scenario: Re-reading a transcript does not double-count
- **WHEN** a transcript is re-ingested after a daemon restart
- **THEN** consumption resumes from the deployed `run_signal_cursor` and the per-turn unique constraint
  absorbs any duplicate, so the Run→…→Workspace rollups are unchanged and the workspace rollup is
  well-defined across projects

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

### Requirement: A budget cap is an open ESCALATION condition with a typed cause — a dispatch circuit-breaker, not a gate
At a hard cap (100%), cost SHALL emit the **already-deployed `BudgetExceeded` fact** (the `EngineEvent` +
its fold arm + `SafetyTrigger::Budget` shipped in 3a — cost emits it, it is **not** re-added here); the
engine escalates through the single safety-net chokepoint by emitting `ESCALATION` **carrying a typed
`cause`** on the condition. The `cause` is **3c-owned net-new** (the deployed `Condition` is
`{id, kind, on, detail}` — M2 did not add a cause; `SafetyTrigger::Budget` is captured today only as a
**detail string**): 3c adds a **`protocol`-side `ConditionCause` enum** (the wire/store-safe projection of
the engine's `SafetyTrigger` — the engine type SHALL NOT leak into `protocol`) threaded through
`Condition` + `EmitCondition` + the `condition` table (the v7 migration) + the hydration `conditions`
projection + the read model + `safety_net`. **A budget cap is NOT a `GateKind` withhold** (`GATE_KINDS`
stays 4): its release semantics differ from a human-judgment gate — a budget clears autonomously
(spend-drop / new month / raised cap), **never** by a human `Approve` — and it is per-scope
(`EntityRef::Project|Workspace`), colliding with M2's at-most-one-gate-per-entity invariant. The open
condition **is** the pause (no boolean); it survives a daemon restart by construction (it is hydrated from
the `condition` table with its `cause`, before the boot `EvaluateReady`).

#### Scenario: The cap escalates once; the open condition pauses; restart cannot un-pause
- **WHEN** spend reaches a hard cap
- **THEN** cost emits `BudgetExceeded`, the engine emits one `ESCALATION` with `cause=Budget` on the scope
  (Project/Workspace), and new dispatch ceases while it is open — including after a restart (the condition
  + its cause are hydrated before any `EvaluateReady`)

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

