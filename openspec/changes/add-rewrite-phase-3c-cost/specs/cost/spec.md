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

### Requirement: The supervisor emits typed cost facts; cost never opens harness files
The **supervisor/adapter** (the one owner of per-harness observation) SHALL emit a typed
**`CostObserved{run, tokens, cost, source}`** fact on the observation channel — for Claude, derived from
the transcript JSONL it already reads — and **cost subscribes to typed facts only**, never opening a
harness file itself (no second per-harness substrate reader; cost's dependency footprint stays
`protocol`-only; harness-agnosticism holds). A harness exposing no cost telemetry yields no fact → the
`Unavailable` arm (never a fabricated figure).

#### Scenario: Cost consumes the typed fact, not the transcript
- **WHEN** a Claude run emits usage in its transcript
- **THEN** the supervisor emits `CostObserved{run, tokens, cost, source}` and cost ingests the typed fact
  (attributing + rolling up), never reading the transcript itself
- **AND** a harness with no cost telemetry yields no fact and the run reports `Unavailable`

### Requirement: Persisted, restart-idempotent rollups along the entity hierarchy
Cost SHALL roll up along the deployed entity FK chain **Run → Bead → Goal → Project → Workspace**
(`Run`/`AgentId` is the leaf; the chain terminates at **Workspace**, the level the monthly cap enforces)
in **persisted cost tables** (a versioned-step migration): per-turn figures keyed by a **natural per-turn
idempotency key with a unique constraint**, plus rollup rows per level. (Board-decided — the "projected"
alternative is struck: cost facts are not in the activity log, and the log's total order is **per-project**,
so a deterministic cross-project **workspace** rollup has nothing to fold over; persistence also gives
boot-time budget evaluation a cheap indexed read before dispatch resumes.) A re-read transcript across a
restart never double-counts — idempotent by the unique constraint.

#### Scenario: Re-reading a transcript does not double-count
- **WHEN** a transcript is re-ingested after a daemon restart
- **THEN** the persisted Run→Bead→Goal→Project→Workspace rollups are unchanged (the per-turn unique
  constraint absorbs the duplicates), and the workspace rollup is well-defined across projects

### Requirement: Budget caps and the alert threshold
Budgets SHALL support: a **workspace monthly cap**; **per-project caps** (enforced per project, scoped to
that project's agents); and a **soft alert threshold** (a % of a cap that, when crossed, raises an **Inbox
notice without pausing** — distinct from the hard cap). Cap precedence (a project cap vs the workspace
cap) SHALL be defined so the tighter applicable cap governs.

#### Scenario: The alert threshold notifies; the cap is separate
- **WHEN** spend crosses the alert threshold (e.g. 80% of a cap)
- **THEN** an Inbox notice is raised and agents keep running (no pause)
- **AND** a per-project cap and the workspace monthly cap each enforce independently, the tighter governing

### Requirement: Budget enforcement is the open condition — no second pause state
At a hard cap (100%), cost SHALL emit a typed **`BudgetExceeded`** fact that the **engine ingests** (3a);
the engine SHALL escalate through the **single** safety-net chokepoint by emitting `ESCALATION` **carrying
a typed `cause` (the `SafetyTrigger`)** persisted on the condition row — still the nine condition kinds (no
tenth), but the trigger survives as **data, not a detail string**. **The open condition IS the pause**:
there is no separate budget-paused boolean — dispatch consults the query "an open `ESCALATION` with
`cause=Budget` on the scope" (see the `dispatch` delta), and **resolving the condition is the un-pause**
(the clear has a definition for free, via the deployed condition-resolution machinery). Because conditions
are persisted with open/resolved state, the pause **survives a daemon restart by construction**. The hard
cap is the **only** way cost influences orchestration state; all other cost figures are inert data.

#### Scenario: The cap escalates once; the open condition pauses; restart cannot un-pause
- **WHEN** spend reaches a hard cap
- **THEN** cost emits `BudgetExceeded`, the engine emits one `ESCALATION{cause: Budget}` on the scope, and
  dispatch ceases new launches while that condition is open — including **after a daemon restart** (the
  condition row persists)
- **AND** resolving the condition is the un-pause (no second state to clear)
