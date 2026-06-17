## MODIFIED Requirements

### Requirement: Cold queries for cost, plan, roster, dependencies, history, and project config

The query surface SHALL add the read paths the UI needs cold, each returning a typed result projected from the
existing write/read model or resolved config (companion `*Tag` + `ALL`, generated via `ts-rs`):
- **`Cost{scope: EntityRef}`** → a `CostRollup` (see `cost`) for any entity level.
- **`Plan{goal}`** → the goal's current structured `Plan`, or **absent** (a valid pre-synthesis state the UI
  handles) — read from the deployed plan artifact.
- **`Roster{goal}`** → the goal's live runs as `RosterEntry` rows carrying **run, role, inhabited entity, run
  state, and the run's harness identity** (which CLI — `Claude|Codex|Gemini|OpenCode|Fake`), projected from
  `run_binding`.
- **`Dependencies{goal}`** → the goal's bead-dependency edges, projected from `bead_dependency`.
- **`GoalHistory{project}`** → delivered/abandoned goals with their outcome (see `state-store`).
- **`ConditionHistory{project}`** → resolved conditions (the Inbox History tab).
- **`ProjectConfig{project}`** → the resolved, UI-relevant per-project settings: the **budget caps + alert
  threshold** (read-only here; editing is a Phase-5 Settings concern), the **lifecycle health settings**
  (stall/restart timeouts, max-workers), posture, and gate modes — projected from the resolved config, never
  re-stored.
- **`RecentActivity{project, limit}`** → a **bounded most-recent tail of the project's War-Log**, returned as
  `Vec<ActivityRow>` where `ActivityRow{topic, seq, event, caused_by}` mirrors the live `Delta` payload, so
  the gateway folds the cold seed through the **same War-Log reducer** as the live `Fleet` stream (one
  projection, two entry points — distinct query, not a duplicate reducer). It SHALL be **`Fleet`-topic
  filtered** (the War-Log source; `AgentStream` is ephemeral and never logged) and SHALL carry the
  per-`(project, Fleet)` **`seq`** the live `Delta`/`read_since` carry — not `log_seq` — so the gateway
  dedups the cold/live overlap by `(topic, seq)`. It is a **bounded tail** (the last `limit`, ordered
  oldest→newest for fold order), genuinely distinct from resume-from-cursor (`read_since` from genesis is
  unbounded and conflates resume with backfill). The gateway issuing it on subscribe + folding it lands with
  the Phase-5 Hub/Project dock that consumes it.

#### Scenario: The co-planning board and the dependency graph hydrate cold

- **WHEN** the UI opens a goal's board and dependency graph
- **THEN** `Plan{goal}` returns the structured plan (or absent), `Roster{goal}` returns the board members with
  their roles, states, and harnesses, and `Dependencies{goal}` returns the DAG edges — none requiring a prior
  Fleet subscription to populate

#### Scenario: The Usage and Lifecycle settings surfaces read their values

- **WHEN** the UI opens the Usage page or the Lifecycle settings page
- **THEN** `ProjectConfig{project}` returns the budget caps + threshold and the health timeouts/max-workers,
  and `Cost{scope}` returns spend — so the meter renders "spend vs cap" and the settings show current values

#### Scenario: The Inbox History and Goal History tabs have a source

- **WHEN** the UI opens the Inbox History tab or a project's Goal History table
- **THEN** `ConditionHistory{project}` returns resolved conditions and `GoalHistory{project}` returns
  completed goals with result/PR/cost/timestamp

#### Scenario: The War-Log dock hydrates cold from a bounded recent tail

- **WHEN** the UI opens the Hub/Project `OrchestratorSurface` dock on a cold load
- **THEN** `RecentActivity{project, limit}` returns the last `limit` `Fleet` activity rows (oldest→newest)
  carrying the same `(topic, seq)` the live stream carries, the gateway folds them through the War-Log
  reducer to backfill recent history, and the subsequent live `Fleet` deltas continue without duplicate or
  gap — no longer an empty War-Log until new activity occurs
