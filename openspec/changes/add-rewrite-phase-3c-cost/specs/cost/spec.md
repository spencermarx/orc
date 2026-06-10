## ADDED Requirements

### Requirement: Telemetry ingest with an honest availability union
Cost SHALL be ingested from agent-CLI telemetry (**Claude Code first**) into per-run **cost + token**
figures, with availability typed as a **`Known | Estimated | Unavailable`** union — never a `$0` or
nullable float. A non-telemetry harness yields `Unavailable`; a derived figure is flagged `Estimated`;
only a real telemetry figure is `Known`. Both the dollar figure **and** the token counts SHALL be retained
through ingest and rollup (so a downstream $/tokens unit selection is a pure read over retained data). The
live aggregate SHALL update on an **honest bounded cadence** (~10s) sourced from real telemetry, never
per-token interpolation.

#### Scenario: Each availability arm is honest
- **WHEN** a run completes on a harness without telemetry / with an estimate / with real telemetry
- **THEN** its availability is `Unavailable` (never `$0`) / `Estimated` (flagged) / `Known` respectively
- **AND** both cost and tokens are retained, and the live aggregate advances on the bounded cadence

### Requirement: Restart-idempotent rollups along the entity hierarchy
Cost SHALL roll up along the deployed entity FK chain **Run → Bead → Goal → Project → Workspace**
(`Run`/`AgentId` is the leaf; the chain terminates at **Workspace**, the level the monthly cap enforces),
**idempotently across restarts** — a re-read transcript never double-counts. The idempotency SHALL bind to
the deployed primitives: **(persisted)** a per-turn idempotency key + a unique constraint; **(projected)**
a deterministic fold over the activity log's total order, inheriting `read-projections`' "rebuild ==
incremental" guarantee and carrying a projection version.

#### Scenario: Re-reading a transcript does not double-count
- **WHEN** a transcript is re-ingested after a daemon restart
- **THEN** the Run→Bead→Goal→Project→Workspace rollups are unchanged (idempotent)

### Requirement: Budget caps and the alert threshold
Budgets SHALL support: a **workspace monthly cap**; **per-project caps** (enforced per project, scoped to
that project's agents); and a **soft alert threshold** (a % of a cap that, when crossed, raises an **Inbox
notice without pausing** — distinct from the hard cap). Cap precedence (a project cap vs the workspace
cap) SHALL be defined so the tighter applicable cap governs.

#### Scenario: The alert threshold notifies; the cap is separate
- **WHEN** spend crosses the alert threshold (e.g. 80% of a cap)
- **THEN** an Inbox notice is raised and agents keep running (no pause)
- **AND** a per-project cap and the workspace monthly cap each enforce independently, the tighter governing

### Requirement: Budget enforcement enters the engine through the safety-net chokepoint
At a hard cap (100%), cost (the bounded context) SHALL emit a typed **`BudgetExceeded`** fact that the
**engine ingests** (3a); the engine SHALL then **pause the fleet** (cease new dispatch) and escalate by
emitting `ESCALATION` — **reusing the existing condition** (no tenth condition kind; the nine-condition
domain model is unchanged), through the **single** safety-net chokepoint (no second escalation path). The
hard cap is the **only** way cost influences orchestration state; all other cost figures are inert data
carrying no status.

#### Scenario: Hitting the cap pauses the fleet and escalates once
- **WHEN** spend reaches a hard cap
- **THEN** cost emits `BudgetExceeded`, the engine pauses new dispatch and emits a single `ESCALATION`
  (via the safety-net chokepoint), and no other cost figure carries a status signal
