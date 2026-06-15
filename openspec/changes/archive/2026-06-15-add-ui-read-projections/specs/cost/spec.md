## ADDED Requirements

### Requirement: Cost is queryable as a rollup at any entity scope
Cost SHALL be readable by the client via a **`Cost{scope: EntityRef}`** query returning a **`CostRollup`** —
the honest `CostFigure` availability union (`Known | Estimated | Unavailable`, never a fabricated $0), the
token totals, **and the applicable cap + alert threshold** for the scope — computed from the persisted
`cost_turn` rollups (Run → Bead → Goal → Project → Workspace) with **no new cost tables**. Returning spend and
cap together in the **query result** lets the meter render "spend vs cap" in one read. Live updates ride a
**`CostUpdated{scope, spend, tokens}`** Fleet delta (see `wire-protocol`) emitted on a **bounded low cadence
(~10s, never per-token)**; the delta carries **spend + tokens only** — the near-static **cap/threshold are NOT
re-shipped on the stream** (they come from the query result). Workspace-scope cost is cross-project and is
served by the `Cost{Workspace}` query rather than a per-project Fleet delta. The applicable cap/threshold are
read from the **resolved `BudgetConfig`** (config-sourced); this requirement covers **reading** budget
settings only — editing them is a Settings-surface concern outside this change.

#### Scenario: The cost meter renders spend versus cap
- **WHEN** the UI queries `Cost{scope: Project}`
- **THEN** the result carries the project's spend (a `CostFigure`), tokens, and the applicable cap + alert
  threshold — and when telemetry is unavailable the figure is `Unavailable` ("no telemetry · ‹harness›"),
  never $0

#### Scenario: Per-bead and per-goal cost resolve
- **WHEN** the UI queries `Cost{scope: Bead}` or `Cost{scope: Goal}`
- **THEN** the rollup sums the relevant `cost_turn` leaves for that scope

## MODIFIED Requirements

### Requirement: Budget caps and the alert threshold (from the resolved BudgetConfig)
Budgets SHALL be read from the deployed resolved **`BudgetConfig`** slice (`workspace_monthly_cap_usd`
root-tier-only, `project_cap_usd`, `alert_threshold`): a **workspace monthly cap** (evaluated over the current
UTC calendar month via the store `Clock`); **per-project caps** (the tighter applicable cap governs); and a
**soft alert threshold**. The cap + threshold for a scope SHALL be **exposed to the client** in the
`CostRollup` (above). The **soft alert SHALL be surfaced as an Inbox notice that does not pause** — realized
as a **`BudgetAlert` FYI condition** with `InboxNotice` routing (see `condition-lifecycle`), **not** a
`tracing` log: when spend enters the alerting band (above the threshold, below the hard cap), the
re-evaluation pass emits a non-pausing `BudgetAlert` condition (`cause = Budget`) **at most once while open**,
and resolves it via `BudgetAlertCleared` whenever the scope is **not alerting** — whether spend dropped back
under the threshold (or the cap was raised / the month rolled) **or** climbed past the hard cap (where the
pausing `Escalation` takes over). This replaces the deployed stub that logged the alert and emitted nothing
("Inbox surfacing is Phase-4"). Dispatch continues throughout; the hard cap remains a separate pausing
ESCALATION.

#### Scenario: The alert threshold raises a non-pausing Inbox notice
- **WHEN** spend crosses the alert threshold (e.g. 80% of a cap) but is under the hard cap
- **THEN** one `BudgetAlert` FYI condition appears in the Inbox (`needs_you = false`, `InboxNotice` routing),
  agents keep running (no pause), and it auto-resolves when the scope leaves the alerting band — whether spend
  drops back under the threshold (cap raised / month rolled) or climbs past the hard cap (where the pausing
  `Escalation` takes over)

#### Scenario: The hard cap still pauses via ESCALATION
- **WHEN** spend reaches the hard cap
- **THEN** the pausing `Escalation{cause: Budget}` condition fires as before — distinct from the soft
  `BudgetAlert` notice
