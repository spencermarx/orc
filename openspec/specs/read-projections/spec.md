# read-projections Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-2-state-engine. Update Purpose after archive.
## Requirements
### Requirement: Projections are deterministic folds over a totally-ordered log
Read projections SHALL remain deterministic folds over the per-project totally-ordered activity log, and the
**Views they project SHALL carry every field the UI renders** — no datum a surface needs may be erased on the
way to the View. Specifically:
- `BeadView` and the `BeadStatusSet` projection SHALL carry the **round-bearing `DomainStatus`** (not the
  round-erased `DomainStatusKind`), so "Reviewing · round N" is representable. This view/projection shape is
  **owned here**; `review-loop` references it for the review semantics and `wire-protocol` for the envelope.
- `BeadView` SHALL carry the **worktree path** (the authoritative record on the bead) and **per-bead age**
  (from `created_at`); `GoalView` SHALL carry **`created_at`** (age) and the goal's **involve-overrides + gate
  state** (the columns exist).
- The **Inbox projection SHALL carry `Condition.cause`** (presently dropped to `None` though persisted).

#### Scenario: A reviewing bead projects its round, worktree, and age
- **WHEN** a bead is in review round 2
- **THEN** `BeadView.status = DomainStatus::Reviewing{round: 2}`, and `BeadView` carries the worktree path and
  `created_at` so the card footer ("worktree · age · cost") renders

#### Scenario: An Inbox row carries its typed cause
- **WHEN** a budget condition is in the Inbox
- **THEN** the projected `InboxEntry`'s condition carries its `cause` (no longer dropped to `None`)

#### Scenario: A merge/conflict state is queryable for the conflict-resolver surface
- **WHEN** beads diverge and a conflict-resolver is engaged
- **THEN** the merge/conflict state (from the deployed `merge_intent`) is projected so the conflict-resolver
  card/pane renders its state (conflicting / resolving / settled), not just the run stream

### Requirement: Rebuild equals incremental fold
A full rebuild of any projection from the activity log — **replayed in the total order** — SHALL **equal**
the state produced by folding the same events incrementally in that order.

#### Scenario: Rebuild matches incremental
- **WHEN** a projection is built incrementally as events arrive and also rebuilt from scratch over the same
  log in its total order
- **THEN** the two resulting states are identical

### Requirement: Projection versioning
Each projection SHALL carry a **version**; bumping the version SHALL trigger a rebuild on the next boot.

#### Scenario: A version bump rebuilds
- **WHEN** a projection's version is increased
- **THEN** the daemon rebuilds that projection from the activity log on boot

### Requirement: Every UI datum has a cold-query source and a live-delta source
The read surface SHALL guarantee that **every datum a UI surface renders is reachable by a cold query**, and
**every datum that mutates during a session also has a live Fleet `EventKind` delta** — so a surface hydrates
from a query and stays current by folding deltas, and the client never invents or mis-derives data the daemon
must own. A surface that can only be hydrated (never folded) or a session-mutating datum with no delta is a
defect this requirement forbids.

#### Scenario: A surface hydrates cold then folds deltas
- **WHEN** the UI opens a surface (e.g. the cost meter, the co-planning board, the bead roster)
- **THEN** a single query returns the current value, and subsequent changes arrive as Fleet deltas the client
  folds onto it — with no datum left sourceless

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

