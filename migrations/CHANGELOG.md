# Migration Changelog

Migration guide for the Orc daemon + web app. Each version section contains everything an operator needs
to move a local install forward — **SQLite schema migrations**, **wire-protocol changes**, and any new
prerequisites or operational steps. The daemon applies schema migrations automatically on boot (migrate →
reconcile → resume); this log explains semantic changes that need human awareness.

<!-- ENTRY FORMAT — for AI assistants editing this file:

Update this file whenever a change: alters the SQLite schema (write model or read projections), changes
the wire protocol in a backward-incompatible way, changes daemon operational behavior, or adds a
prerequisite.

Entry types (in order within each version):

1. SCHEMA MIGRATIONS (applied automatically on daemon boot):
   ### `<table/column>` — Additive | Backfilled | Destructive
   **What changed / Why / Auto-applied step / Power-loss & rollback notes**
   - Additive  = new nullable column / new table → forward-only, no data transform.
   - Backfilled = new column populated from existing rows in the same migration transaction.
   - Destructive = drops/renames; call out irreversibility and the boot integrity-check behavior.

2. WIRE-PROTOCOL CHANGES (regenerated from the domain model via ts-rs):
   ### `<Command|Query|Event>` — Compatible | Breaking
   **What changed / Why / Client impact / Resume-cursor or idempotency implications**

3. OPERATIONAL CHANGES:
   ### <area> — Brief description
   **What changed / Why / Action required (if any)**

Always include "Why", concrete before/after, default behavior, and the rollback story (git revert of the
change; the daemon preserves prior state in git history and the activity/outbox log). The domain model is
the single source of truth — never describe a wire type that is not generated from it. -->

---

## Phase-5 backend predecessors — BF-1…6 (`SCHEMA_VERSION` 8 → 9)

The `add-phase5-backend-predecessors` change closes the six backend gaps that block the Phase-5 operator
screens. One contiguous `Step{version: 9}` (steps 1–8 untouched); the rest is wire-protocol + supervisor
behavior, no further schema change.

### `goal.planning_seed` — Additive

**What changed:** a nullable `planning_seed TEXT` column on the `goal` row — the co-planning board's
**planning input** (the user's direction or pasted plan), **distinct from the goal's display `name`**.
**Why:** `launch_roster` previously overloaded the goal *name* as the board seed, so a one-line name could
never be a `Critique` of a pasted plan and a pasted plan would pollute the name. `CreateGoal`/`GoalCreated`
now carry `planning_seed`; the seam persists it; `launch_roster` reads **it** (the `goal_name`-as-seed read
is deleted). **Auto-applied step:** `ALTER TABLE goal ADD COLUMN planning_seed TEXT` (nullable, no data
transform). **Power-loss & rollback:** additive forward-only; existing goals carry `NULL` (the valid Draft
compose-from-scratch state). Rollback = git revert; a `NULL` seed is the documented default.

### `AgentAwaitingInput.detail`, `AgentOutput.bytes` — Breaking (wire)

**What changed:** `AgentAwaitingInput` now carries **`detail: AwaitingDetail`** (`Permission | Question |
Menu{options} | Unknown`) in place of `kind: AwaitingKind`, so a menu await reaches the UI with its
renderable options; `AgentOutput` now carries **`bytes: TerminalBytes`** (raw VT bytes, valid-UTF-8 by
construction) in place of `chunk: String`. **Why:** options were unrepresentable on the old `{kind}` shape,
and the stream is now the **raw `pipe-pane` byte tail** (SGR/CSI intact) rather than normalized capture
text — a meaning change made type-honest. **Client impact:** direct cutover (no dual-kept field); the
existing TS consumers were re-pointed to the renamed fields in the same change. **Resume/idempotency:**
none — `AgentStream` stays ephemeral/non-resumable; `TerminalBytes` is never persisted.

### `QueryKind::RecentActivity{project, limit}` — Compatible (wire)

**What changed:** a new cold query returning a bounded most-recent **Fleet** tail of the `activity_log`
(`Vec<ActivityRow>`, oldest→newest) so the War-Log dock hydrates cold and folds through the same reducer as
the live stream. **Why:** the dock was an empty War-Log until new activity occurred. **No schema change** —
the `activity_log` already carries every column it reads.

### Boot health override — Operational

**What changed:** the engine `HealthPolicy` is resolved at boot from `ORC_HEALTH_STALL_MS` /
`ORC_HEALTH_RESTART_MS` / `ORC_HEALTH_MAX_RESPAWNS` (parsed in `DaemonConfig::from_env` like `ORC_PORT`),
threaded through `ServeConfig` → `serve()`. **Why:** lets an e2e daemon run a fast stall→respawn policy in
wall-clock. **Action required:** none — **production defaults are unchanged** (15 min stall / 30 min restart
/ 3 respawns); only an explicitly-set env var overrides them.

---

## UI read-projection surface — the Phase-4 backend predecessor (`SCHEMA_VERSION` 7 → 8)

The `add-ui-read-projections` change closes the 22 read-projection gaps the Phase-4 board found: every datum
a UI surface renders gains a **cold-query source** and, where it mutates during a session, a **live Fleet
delta**. One contiguous `Step{version: 8}` (steps 1–7 untouched). No write-model data rewrite.

### SCHEMA MIGRATIONS (applied automatically on daemon boot)

#### `bead` / `goal` — Backfilled (`created_at`)

**What:** `created_at INTEGER NOT NULL` on both, **backfilled** for existing rows from each entity's first
`activity_log` row timestamp (`MIN(ts)` of the row whose event names the id — its honest creation time);
new rows are stamped by the write path at creation. **Why:** age ("3h ago") is unrepresentable without a
creation timestamp; following the v5 precedent, a NULL would be a typed hole. **Power-loss:** `ALTER … NOT
NULL DEFAULT 0` + an in-step backfill `UPDATE`; forward-only.

#### `goal_outcome` — Additive (new table)

**What:** `goal_outcome(goal_id PRIMARY KEY, project_id, result, merged, pr_id, final_cost, at_ms)` — the
goal completion record persisted **in the delivery/abandon transaction**: the result (`Delivered |
Abandoned`), the merged flag, the PR/merge id, a completion timestamp, and a **point-in-time `final_cost`
snapshot** (NULL iff spend was `Unavailable`). **Why:** the Goal History table ("merged · PR#412", cost,
when) had no source; `final_cost` is an explicit snapshot (a live `Cost{Goal}` MAY diverge if cost is
re-ingested post-completion — History reports the snapshot). **Power-loss:** forward-only `CREATE`.

#### `activity_log` — Additive (`caused_by`)

**What:** `caused_by TEXT` (nullable `CorrelationId`) — **War-Log provenance**: the correlation minted from
a command's `Command.id` at its cascade root, written by the imperative-shell post-commit re-feed under the
connection lock so the resulting `Delta`s echo it. **Never** the dedup `idempotency_key` (a `Duplicate`
redelivery shares that), **never** inside the `EventKind` JSON (a sibling column, inert to replay →
rebuild-equals-incremental holds). Autonomous/liveness/agent-output events carry NULL. **Why:** the War Log
attributes a fan-out (gate-release → status → dispatch) to the action that caused it; read-your-writes stays
the synchronous `CommandResult`, not a per-delta contract. **Power-loss:** forward-only `ALTER`.

#### `inbox` — Additive (`cause`) + projection rebuild (`INBOX_VERSION` 1 → 2)

**What:** `cause TEXT` (nullable `ConditionCause`) on the Inbox projection; the projection **rebuilds** from
the log under the bumped `INBOX_VERSION` (`cause` is present on the `ConditionEmitted` events, so
rebuild-equals-incremental holds). The projection filter widens to admit `routing ∈ {Inbox, InboxNotice}`.
**Why:** the deployed projection dropped `Condition.cause` to `None`; the §12 Inbox row must show its budget
identity. **Power-loss:** projection rebuild is idempotent (deterministic fold over the durable log).

### WIRE-PROTOCOL CHANGES (regenerated from the domain model via ts-rs)

#### `ConditionKind` / `Routing` / `AutoResolveTrigger` — Breaking (10th kind + orthogonal routing)

**What:** New `ConditionKind::BudgetAlert` (`CONDITION_KINDS` 9 → 10) — the soft budget alert as an **FYI,
non-pausing** condition (`needs_you = false`, `cause = Budget`) with the matching 10th
`AutoResolveTrigger::BudgetAlertCleared`. `Routing` becomes a **three-variant enum `Inbox | InboxNotice |
Ambient`**, declared per descriptor and **orthogonal to `needs_you`** (the single total invariant is
`needs_you == Yes ⟹ routing == Inbox`; the deployed `Fyi ⇔ Ambient` biconditional is replaced). `BudgetAlert`
declares `InboxNotice`; `Capacity`/`PlanInvalidated`/`GoalComplete` keep `Ambient`. **Client impact:**
additive readers ignore the new kind; the needs-you rollup stays `needs_you`-keyed (an `InboxNotice` never
inflates the count). This replaces the deployed `tracing::info!` budget-alert stub.

#### `DomainStatus` on `BeadView` / `BeadStatusSet` — Breaking (round-bearing, direct cutover)

**What:** `BeadView.status` and the `BeadStatusSet` event carry the **round-bearing `DomainStatus`** (not the
round-erased `DomainStatusKind`), so `Reviewing{round}` ("REVIEWING · R2") is representable; the erasure is
**deleted**. **Client impact:** a client reading `BeadView.status`/`BeadStatusSet` now narrows on the tagged
`DomainStatus` union. The `SetBeadStatus` command is unaffected (round is engine-owned).

#### `QueryKind` / `QueryResultKind` — Compatible (new cold queries)

**What:** `Cost{scope: EntityRef}` → `CostRollup` (the honest `CostFigure` union + tokens + the applicable
cap/threshold); `Plan{goal}` → the structured `Plan` (or absent); `Roster{goal}` → `RosterEntry[]` (run,
role, entity, run state, **harness identity**); `Dependencies{goal}` → edges; `GoalHistory{project}` →
completed goals + outcome; `ConditionHistory{project}` → resolved conditions; `ProjectConfig{project}` → the
resolved UI-relevant settings (budget caps + threshold, health timeouts/max-workers, posture, gate modes —
read-only). Each with its companion `*Tag` + `ALL`. **Client impact:** additive.

#### `EventKind` — Compatible (new live deltas)

**What:** `CostUpdated{scope, spend, tokens}` (spend+tokens only, bounded ~10s cadence — the cap/threshold
ride the query, not the stream; workspace cost is query-only); `PlanRevised{goal, plan}` (emitted **after**
the artifact write); `ReviewVerdictReached{on, verdict, round}` (the Session verdict line). `GoalView` gains
`created_at` + involve-overrides + gate state; `BeadView` gains `created_at` + the worktree path.

#### `ServerMessage::Resync` / backpressure — Breaking (new variant) + Compatible

**What:** A new `ServerMessage::Resync{project, topic, from}` names a lagged `(project, topic)` pair. The
`Hub` lag flag is now tracked **per `(project, topic)`** (not one per-connection bool — direct cutover),
consuming the deployed-but-unread `Hub::is_lagged`. Per-topic semantics: `Fleet` (durable) → re-`Subscribe`
from cursor + daemon replays via `read_since`; `AgentStream` (ephemeral) → an honest "reconnected" seam (no
replay; bytes are gone). `Delta` gains the optional `caused_by` provenance field (above). **Why:** a
backpressure drop was **silent**; the client now deterministically recovers per pair. **Client impact:**
handle `Resync` (re-subscribe for Fleet; surface a seam for AgentStream).

### OPERATIONAL CHANGES

#### The soft budget alert is now a real Inbox notice

**What:** Crossing the alert threshold (below the hard cap) emits one **non-pausing** `BudgetAlert` FYI
condition (`InboxNotice` routing) — emitted **at most once while open** and resolved via `BudgetAlertCleared`
whenever the scope leaves the alerting band (spend `Within` **or** `Exceeded`, so a hard-cap crossing doesn't
strand it — the pausing `Escalation` takes over). Dispatch never pauses on `BudgetAlert`. This replaces the
deployed `tracing::info!(... "Inbox surfacing is Phase-4")` stub. **Action:** none — automatic from the
existing `[budgets]` config.

---

## Cost bounded context — persisted per-turn cost + the typed condition cause (`SCHEMA_VERSION` 6 → 7)

The `add-rewrite-phase-3c-cost` change meters real agent-CLI spend, rolls it up the entity subtree, and
governs it with budgets — **never blocking the pure orchestration fold**. Budget enforcement is an **open
`ESCALATION{cause:Budget}` condition** a `ready()` circuit-breaker consults (released **autonomously** by
cost re-evaluation, never a human `Approve`); it is **not** a `GateKind`. One contiguous `Step{version: 7}`
(steps 1–6 untouched).

### SCHEMA MIGRATIONS (applied automatically on daemon boot)

#### `cost_turn` — Additive (new table)

**What:** `cost_turn(run, turn_index, availability, cost_usd, tokens, at_ms, PRIMARY KEY (run, turn_index))`
— the persisted, restart-idempotent cost **leaf**. One row per agent turn; the **honest availability union**
means `cost_usd`/`tokens` are **NULL iff `availability='Unavailable'`** (never a fabricated `$0`). **Why:**
rollups (Run→Bead→Goal→Project→Workspace) sum up the entity FK chain over this persisted source; the
**per-turn primary key** is the idempotency backstop, so re-reading a transcript after a restart re-ingests
the same turns and the duplicate is absorbed — the rollups never double-count. `at_ms` stamps the
observation (clock-as-data) for monthly-window budget accounting. **Power-loss:** forward-only `CREATE`.

#### `condition` — Additive (`cause`)

**What:** `cause TEXT` (nullable `ConditionCause`) — the **typed reason** an escalation was raised
(`MaxRounds | ConflictUnsettled | OutOfScope | Dead | Budget`), the wire/store projection of the engine's
internal `SafetyTrigger` (M2 captured this only as a free `detail` string). **Why:** the budget
circuit-breaker keys on an open `Escalation` with `cause=Budget`; persisting the cause means the pause
**survives a restart** (hydration rebuilds the open condition + its cause before the boot `EvaluateReady`).
`CONDITION_KINDS` stays **9** — the cause is a separate typed projection, not a 10th kind. **Power-loss:**
forward-only `ALTER … ADD COLUMN`.

### WIRE-PROTOCOL CHANGES (regenerated from the domain model via ts-rs)

#### `Condition` / `EmitCondition` / `ConditionEmitted` — Breaking (new `cause` field)

**What:** Each gains **`cause: ConditionCause | null`**. New string union **`ConditionCause`** (5 variants)
+ the cost boundary types **`CostObserved{run, turn_index, figure}`**, **`CostFigure`** (the
`Known | Estimated | Unavailable` availability union + `CostFigureTag`), and **`BudgetConfig`** (the resolved
budget slice, moved into `protocol` so the cost crate stays `protocol`-only). **Client impact:** additive
for readers; a client constructing `EmitCondition` supplies `cause` (`null` for non-budget conditions). The
cost/budget types do **not** ride `EventKind`/the live WS wire — only their folded consequences do.

### OPERATIONAL CHANGES

#### The budget circuit-breaker — `ready()` now consults the open budget escalation

**What:** `ready()` returns early (emits no new launches) for a project while an open `Escalation{cause:
Budget}` is on the project **or its workspace** — **composing with** (not replacing) M2's per-bead
`GateKind::Dispatch` withhold. **Why:** the deployed `ready()` consulted no condition, so a budget escalation
surfaced but launches continued (a no-op pause). The un-pause is **autonomous** — cost emits `BudgetCleared`
when spend drops under the (new-month/raised) cap → the engine resolves the escalation (via
`EscalationHandled`), never a human `Approve`. **Action:** set `[budgets]` caps in `.orc/config`
(`workspace_monthly_cap_usd` root-tier-only, `project_cap_usd`, `alert_threshold`); the soft alert raises an
Inbox notice without pausing.

---

## Co-planning Architecture Board — the Plan value + the durable Plan gate (wire only, no schema)

The `add-rewrite-phase-3b-co-planning-board` change adds the multi-agent planning board. It rides M2's
existing `withheld_gate` table (**no schema migration**): a presented plan is withheld as a durable
`GateKind::Plan` gate.

### WIRE-PROTOCOL CHANGES (regenerated from the domain model via ts-rs)

#### `AgentCommand::Approve` — Breaking (`plan_version`)

**What:** `Approve{on}` → **`Approve{on, plan_version: number | null}`** — a `GateKind::Plan` approval
carries the plan version it approves (a stale-version approval is rejected by the fold); the four non-plan
gates carry `null`. New string union member **`GateKind::Plan`** (`GATE_KINDS` 4 → 5;
`paired_condition(Plan)=PlanReview`, so the generic `Approve` release resolves `PLAN_REVIEW`). New
**`Plan`** value (`version`, `mode: PlanMode {Draft|Extend|Critique}`, `beads: PlannedBead[]` with
plan-local string dependency keys, `decision_points`) + its `plan.json`/`plan.md` artifacts under
`{project}/.orc/goals/<goal_id>/`. **Client impact:** a client constructing `Approve` supplies
`plan_version` (`null` for dispatch/merge/goal-review/delivery). The `Plan` value does **not** ride
`EventKind`/the live WS wire — only its folded consequences (`GateWithheld`, `ConditionEmitted`,
`BeadCreated`) do.

### OPERATIONAL CHANGES

#### The Plan phase launches a board roster

**What:** Entering Plan launches a roster of `BoardMember` agents (the project's `[board] roster`, or the
built-in **default five** — Lead Architect, Principal Eng ×2, Security, Data — when unconfigured); the
Captain synthesizes a `plan.json`, presented behind the durable `GateKind::Plan` gate. **Action:** author
`personas/{lead-architect,principal-eng,security,data}.md` exist by default; override per project under
`{project}/.orc/`. Board members count against the per-project worker cap.

---

## Restart and resume continuity (`SCHEMA_VERSION` 5 → 6)

The `add-restart-and-resume-continuity` change makes a mid-goal daemon restart continue the goal
(nothing stranded, nothing double-applied) and completes the per-`(project, topic)` WS resume. One
contiguous `Step{version: 6}` (steps 1–5 untouched). **Depends on the goal-review gate (M2)** — the
rebuild consumes M2's withheld-gate + goal-round records.

### SCHEMA MIGRATIONS (applied automatically on daemon boot)

#### `run_binding` — Additive (`role`)

**What:** `role TEXT` (`AgentRole`, nullable for pre-v6 bindings whose role lived only in pane
metadata + logged events; recorded at spawn from v6 on). **Why:** the boot **fleet reconcile** reads
it to restore a live run's in-flight posture — engineer → dispatched/assigned (completing a
`BeadAssigned` lost to the spawn/assign two-transaction crash window), conflict-resolver → resolving,
reviewer → mid-review, captain → the goal's delivery recipient — so a **second worker is never
launched onto work a live worker inhabits**. The fold ignores `AgentSpawned`, so the role was
previously unrecoverable from the write model.

#### `run_signal_cursor` — Additive (new table)

**What:** `run_signal_cursor(run PRIMARY KEY, consumed INTEGER NOT NULL DEFAULT 0)` — the **durable
per-run domain-signal consumption cursor** (how many of a run's ordered transcript markers the
supervisor has already folded). **Why:** the supervisor's marker cursor was in-memory, so a
transcript re-read **across a restart** would re-fold a worker `NeedsReview` (re-entering review +
re-launching a reviewer); the one-verdict-per-run claim covered only verdicts. The durable cursor
makes a re-read fold **nothing** twice. **Power-loss:** advanced after each fold; a lost advance at
worst re-reads the last marker (absorbed by the claim / the idempotent transitions).

### WIRE-PROTOCOL CHANGES (regenerated from the domain model via ts-rs)

#### `Subscribe` / `Snapshot` / `Delta` / `Unsubscribe` — Breaking (project scope)

**What:** Each carries a mandatory **`project: ProjectId`** scope. A subscription is now **one per
`(project, topic)` pair**, each with its own `from` cursor; the `Snapshot`/`Delta` a client receives
name their project, so two projects' independent sequence spaces are **demuxable**. The server-side
per-connection resume bookkeeping is keyed per pair (the deployed single scalar cursor across pairs
is replaced — direct cutover). **Why:** the deployed resume satisfied only the hardcoded system
project; a two-project client could not demux interleaved deltas. **Client impact:** subscribe per
project; read the project scope off each delta. **Resume:** honored against the durable
per-`(project, topic)` cursor store — a reconnect (or a daemon restart) resumes **every** project's
stream with no gap/dup. The persisted `Seq` is `i64` in the store while the wire `Seq` is `u32`; the
boundary cast at the wire edge is acceptable for v1 (4B deltas per pair) — widening the wire `Seq` is
a deliberate future wire change, not an accident.

### OPERATIONAL CHANGES

#### Boot slot — orchestration rebuild before supervision resumes

**What:** Boot is now **migrate → integrity → rebuild-read → reconcile-merges → seed-config →
hydrate-orchestration (hydrate + fleet reconcile + crash windows) → resume supervision/signals → one
`EvaluateReady` per project**. The orchestration fold state is **hydrated from the durable system of
record** (authoritative columns + open conditions + withheld gates + the bead/goal review rounds +
`run_binding`), **never** by replaying the activity log through the live fold (replay re-emits
launches/briefs/provisioning under fresh idempotency keys). **Why:** boot built
`OrchestrationState::default()` and resumed supervision immediately — a boot transcript re-read
claimed a verdict durably and dropped it into the empty fold. **Crash windows:** a
dispatched-but-unprovisioned bead is re-provisioned; a reviewer verdict claimed but whose outcome is
absent is surfaced as an **ESCALATION** (never silently dropped). **Action:** none — automatic.

---

## Goal-review gate — the durable goal-review round + gates-as-data (`SCHEMA_VERSION` 4 → 5)

The `add-goal-review-gate` change (M2) turns `GOAL_REVIEW` into a **blocking human involve-gate** and makes
**gates durable data** (the record `add-restart-and-resume-continuity` rebuilds in-flight gates from), and
binds the previously-dead **goal-tier review verdict** to an authoritative round. One contiguous
`Step{version: 5}` (steps 1–4 are untouched — an on-disk v4 database takes the v4→v5 path).

### SCHEMA MIGRATIONS (applied automatically on daemon boot)

#### `goal_review` — Additive (new table) + Backfilled

**What:** A new `goal_review(goal_id PRIMARY KEY, project_id, round INTEGER NOT NULL DEFAULT 0)` — the
**authoritative goal-review round**, the goal-tier analog of `bead_review.round`. Born with each goal at
round 0 (`GoalCreated`) and incremented on the **non-Review → Review** `GoalPhaseSet` transition (mirroring
the bead rule). Existing goals are **backfilled** a round-0 row in the same migration step (a NULL would be
a typed hole). **Why:** the goal reviewer's verdict binds to this round at spawn (`apply_spawn` now binds
`(Reviewer, Goal)`), so a goal-tier verdict folds live + is stale-droppable — before M2 it was warn-dropped
on a NULL bound round (the goal reviewer was dead live). **Power-loss:** create + backfill in one
transaction; forward-only.

#### `withheld_gate` — Additive (new table)

**What:** `withheld_gate(project_id, gate_kind, on_kind, on_id, emitted_seq, PRIMARY KEY (project_id,
on_kind, on_id))` — the **durable** gate record, the analog of the `condition` table. The primary key makes
**"at most one withheld gate per entity"** a schema invariant. Written/cleared through the transactional
seam (`WithholdGate`/`ReleaseGate` → `GateWithheld`/`GateReleased` activity events), so a withheld gate
**survives a daemon restart**. **Why:** the two deployed in-memory gate booleans
(`awaiting_merge_approval`, `delivery_pending`) were lost on restart — a bead would sit stuck in `Reviewing`
with a no-op `Approve`. **Power-loss:** the activity append + the row write/delete share the command's one
transaction. **Rollback note:** `git revert` of the change; the gates re-derive from config + the live
fleet on the next boot.

### WIRE-PROTOCOL CHANGES (regenerated from the domain model via ts-rs)

#### `EntityCommand` / `EventKind` — Compatible (new variants)

**What:** New entity-lifecycle commands **`WithholdGate{project, kind, on}`** / **`ReleaseGate{project,
kind, on}`** and their paired activity events **`GateWithheld{kind, on}`** / **`GateReleased{kind, on}`**,
carrying the new **`GateKind`** string union (`Dispatch | Merge | GoalReview | Delivery`). Each variant has
its companion `EntityCommandTag`/`EventTag` (now 11 / 19). The earlier "no new wire types" claim is
withdrawn — gate durability requires the command/event pair. **Client impact:** additive — existing
clients ignore the new variants; a client rendering gate state reads `GateWithheld`/`GateReleased` on the
`Fleet` topic. **Resume/idempotency:** unchanged — the new events ride the same per-`(project, topic)`
sequence; the generic `Approve{on}` release resolves the gate's paired condition (no open-condition leak).

### OPERATIONAL CHANGES

#### The dispatch gate is now wired

**What:** `ready()` consults `gates.dispatch` (default `Ask`): under an **Interactive** posture a ready
bead is now **withheld** (a `GateKind::Dispatch` gate) and awaits an explicit `Approve` before launching —
the deployed-but-unimplemented "Approve dispatch" requirement, now real. **Why:** the deployed `ready()`
launched unconditionally. **Action:** a project that relied on auto-dispatch under Interactive must set
`[approval] ask_before_dispatching = "auto"` (or run YOLO) — YOLO never pauses at any gate, so the headless
golden path is unaffected.

#### Goal-review hooks gain their fold reader

**What:** `[review.goal] how_to_determine_if_review_passed` and `how_to_address_review_feedback` move from
the opaque `RoutedHooks` slice onto the fold's `OrchestrationConfig` (M2 owns these readers): the judgment
rides the goal reviewer's kickoff brief; the feedback rides the corrective-bead brief. Routed verbatim,
never parsed. **Action:** none — same `.orc/config` keys.

---

## Phase 0 — Foundation baseline

The greenfield rewrite begins here. This is a **direct cutover** from the original bash CLI + tmux-pane
TUI: that system is removed wholesale and lives only in git history. There is no migration path from the
v1 file-based state (`.worker-status`/`.worker-feedback`) or the Beads/Dolt work-tracking store — the new
daemon stores all state in SQLite from a clean slate.

### Operational baseline

- The daemon boot sequence is **migrate → reconcile against the live tmux fleet → resume**. Agent identity
  is rebuilt from durable pane metadata (`@orc_*` options + the activity log), not from in-memory process
  state, so a daemon restart re-discovers running agents exactly once.
- State lives in a single SQLite file (WAL mode) per workspace, with multi-project isolation via a
  `project_id` foreign key (not file-per-project).
- The wire protocol is generated from the Rust domain model and guarded by a drift gate; clients reconnect
  using a per-topic monotonic sequence number as a resume cursor.

No schema or wire migrations precede this baseline. Subsequent phases append their migrations below.

---

## Live execution path — the typed project class + repo location + bead detail/identity (`SCHEMA_VERSION` 2 → 3)

The `complete-live-execution-path` change closes the gap between the deployed orchestration fold and
the real world: projects gain the repository location git ops execute against, beads gain their work
detail and their **provision-recorded** branch/worktree identity, and goals gain the per-goal involve
overrides. One contiguous `Step{version: 3}` (step 2 is untouched — an on-disk v2 database takes the
v2→v3 path).

### SCHEMA MIGRATIONS (applied automatically on daemon boot)

#### `project` — Backfilled (table rebuild)

**What:** `kind TEXT NOT NULL CHECK (kind IN ('system','real'))` — the **typed project class** — plus
`repo_path`/`worktree_root` (nullable) and `default_branch TEXT NOT NULL DEFAULT 'main'`, with the
table-level `CHECK (kind = 'system' OR (repo_path IS NOT NULL AND worktree_root IS NOT NULL))`.
Added via the standard SQLite **table rebuild** (a CHECK cannot be `ALTER`ed in); the seeded
`proj-system` row is backfilled `kind='system'` in the same step. **Why:** "a real project has a
repo" becomes schema-enforced and the system-project exemption keys off a typed discriminant, not
magic-id comparisons; `apply_git` builds its `GitTopology` from these columns and is never invoked
for `kind='system'`. **Power-loss:** the rebuild + backfill run in the step's single transaction.
The migration runner now brackets the steps with `PRAGMA foreign_keys=OFF` … `foreign_key_check` …
`ON` (a pragma is a no-op inside a transaction), so the rebuild cannot orphan child references.
**Rollback note:** a pre-v3 `real` row without a repo location fails the copy loudly — repo paths
are never invented.

#### `bead` — Additive

**What:** `description` + `acceptance_criteria` (`TEXT NOT NULL DEFAULT ''`) — the work detail the
dispatch brief composes — and the **provision-recorded** `branch`/`worktree` (nullable). **Why:**
`NULL` = not-yet-provisioned is a typed state (merge-before-provision unrepresentable); after
provisioning every consumer (launch-cwd, ff-merge/rebase, the merge-intent journal, reconcile) reads
the **record**, never recomputes from the rule or `worktree_root`.

#### `goal` — Additive

**What:** `involve_plan` / `involve_goal_review` / `involve_delivery` (nullable typed
`InvolveChoice`) — the per-goal involve-override carriers (`NULL` = the project config default).

### WIRE-PROTOCOL CHANGES (regenerated from the domain model via ts-rs)

#### `CommandKind` — Breaking (split by family) + Breaking (creation payloads)

**What:** The command union is **split by family** — `CommandKind = Entity(EntityCommand) |
AgentControl(AgentCommand)` under one wire wrapper (doubly discriminated: `family` → `command`),
with companion `EntityCommandTag`/`AgentCommandTag` + `CommandFamily` (replacing the flat
`CommandTag`). Routing an agent-control command to the store seam is now **unrepresentable**.
New agent-control verbs: **`Approve{on}`** (releases a withheld Interactive gate) and
**`ProvideAnswer{on,text}`** (answers an open QUESTION / clears a BLOCKED — the worker resumes);
`Launch` gains the typed **`persona: PersonaRef`** selector. `CreateProject` gains
`repo_path`/`worktree_root`/`default_branch?` (absent → `main`, resolved by the seam); `CreateGoal`
gains `involve: InvolveOverrides`; `CreateBead` gains `description`/`acceptance_criteria`.
**Client impact:** all command constructors change shape (`{"family":"…","command":"…",…}`).

#### `EventKind` / views — Compatible (richer payloads)

**What:** `ProjectCreated` carries the repo location + the **resolved** `default_branch`;
`GoalCreated` carries the involve overrides; `BeadCreated` carries the work detail. `ProjectView`
surfaces `kind: ProjectKind` ("system" | "real") + the repo location; `BeadView` surfaces the detail
and the typed `provision: BeadProvision | null` record. **Resume/idempotency:** unchanged — the
activity log stores the richer payloads under the same per-`(project, topic)` sequence.

### OPERATIONAL CHANGES

#### The launch carrier + persona resolution

**What:** Every launch resolves its persona through the typed order
(`{project}/.orc/{stem}.md` > `{personas_dir}/{stem}.md`, additive) — the personas directory comes
from **`ORC_PERSONAS_DIR`** (default `personas/`). The orchestration default config template is
supplied by the composition root (`ServeConfig::orch_base`) until config-resolution loads
`.orc/config` per project. **Action:** none for defaults; set `ORC_PERSONAS_DIR` to relocate.

---

## Phase 2 — State engine + domain persistence (`SCHEMA_VERSION` 1 → 2)

Phase 2 turns the minimal Phase-0/1 store (a resume cursor + the write-intent journal) into the CQRS-lite
state engine: a normalized write model, an append-only activity/outbox log, read projections, condition
emission + the Inbox queue, the git branch topology, and SQLite work-tracking. Migrations are now applied
by a **versioned-step runner** (ordered steps, each in one transaction, able to alter/backfill) rather than
the Phase-0 single `CREATE IF NOT EXISTS` batch.

### SCHEMA MIGRATIONS (applied automatically on daemon boot)

#### `workspace` / `project` / `goal` / `bead` / `bead_dependency` / `bead_review` / `condition` — Additive

**What:** The normalized write model (the system of record), every project-scoped table carrying a
`project_id` foreign key. `bead_review` holds the **authoritative** `(round, domain_status, run_state)` —
the review-round counter is a column, never a projection artifact (the §25 safety net reads it directly).
`condition` stores open conditions with their resolution key `(auto_resolve_on, on_kind, on_id)` + an
`open|resolved` state; `RESOLVED` is a log entry, never a row/filter. **Why:** populate + persist the
already-deployed domain model. **Power-loss:** forward-only `CREATE`; no data transform.

#### `activity_log` — Additive

**What:** The append-only War Log + WS delta source — a single per-project total order (`log_seq`, i64)
with a per-`(project, topic)` `seq` (i64, unique) derived from it that is the durable resume cursor.
Retained in full (no compaction in Phase 2). **Terminal/stream bytes are never stored here** (they live in
the Phase-1 `pipe-pane` logs); only typed domain events. **Why:** a single total order makes cross-topic
projections (the Inbox) and "rebuild == incremental" well-defined.

#### `topic_cursor` — Backfilled

**What:** Rebuilt project-scoped: `(project_id, topic)` primary key, `seq` as i64. Existing v1 cursor rows
are backfilled under the reserved **system project** (`proj-system`). **Why:** multi-project isolation +
no `u32` wrap on the unbounded log. **Power-loss:** the v1→v2 step copies rows in one transaction.

#### `idempotency` / `run_binding` / `merge_intent` / `projection_version` / `inbox` — Additive

**What:** Durable command idempotency `(idempotency_key PRIMARY KEY, command_outcome, applied_at)` (full
retention, no TTL); the run→entity binding persisted atomically at spawn; the reconcilable git↔SQLite merge
journal (keyed on `bead_id` + the expected post-merge sha); read-model/**projection** versions tracked
**separately** from the write-schema version; the live Inbox queue projection. **Why:** "synchronous
read-after-write" + "committed idempotency" + the cross-system merge reconcile become real.

#### Seed: the system workspace/project

**What:** `ws-system` / `proj-system` are seeded so fleet-level + un-orchestrated (Phase-1) activity has a
project to anchor to. Orchestrated projects are created via `CreateProject`.

### WIRE-PROTOCOL CHANGES (regenerated from the domain model via ts-rs)

#### `CommandKind` — Breaking (`Launch`) + Compatible (additions)

**What:** Nine entity-lifecycle commands added (`CreateProject`/`CreateGoal`/`CreateBead`/`SetGoalPhase`/
`AddBeadDependency`/`AssignBead`/`SetBeadStatus`/`EmitCondition`/`ResolveCondition`). `Launch` now carries
the **`inhabits: EntityRef`** the run inhabits (bound atomically at spawn — no unbound window). **Client
impact:** clients constructing `Launch` must supply the inhabited entity (a fleet run inhabits the system
project). Each variant has its companion `CommandTag`.

#### `EventKind` — Compatible

**What:** Nine activity events added (`ProjectCreated`/`GoalCreated`/`BeadCreated`/`GoalPhaseSet`/
`BeadDependencyAdded`/`BeadAssigned`/`BeadStatusSet`/`ConditionEmitted`/`ConditionResolved`), each tagged.
`ConditionResolved` is the `RESOLVED` log entry, naming the resolution key `(trigger, on)`.

#### `QueryKind` / `QueryResultKind` — Compatible

**What:** Read-model snapshot queries added (`Projects`/`Inbox`/`Goals`/`Beads`) returning `ProjectView`/
`GoalView`/`BeadView`/`InboxEntry`; these enums gained their **first** `QueryTag`/`QueryResultTag` companions
(mirroring the `CommandTag`/`EventTag` convention). **Resume:** agent terminal output now streams on the
ephemeral `AgentStream` topic (not persisted); durable domain deltas stream on `Fleet` and resume from the
activity log.

### OPERATIONAL CHANGES

#### Command seam — direct cutover

**What:** The walking-skeleton in-memory topic log + idempotency registry are **removed**. Every command
runs in one SQLite transaction (durable idempotency → write-model → activity-log append → live projection →
commit), broadcasting only after commit; the durable `activity_log` is the source of sequence + history.
**Action:** none — greenfield, no on-disk data.

#### Boot order + backup

**What:** Boot is **migrate-write → integrity-check (fail-fast on corruption) → migrate/rebuild read
projections → reconcile (git merges) → resume**. A corrupt database **halts boot with a typed error**
rather than serving. A WAL-safe **backup** entry point (`VACUUM INTO`) produces a consistent snapshot while
the daemon runs.

#### `synchronous=NORMAL` power-loss window — documented

The store runs WAL + `synchronous=NORMAL`. The trade-off: on an **OS crash or power loss**, the **last
committed transaction(s) since the most recent WAL checkpoint may be lost**, but the database is **never
corrupted** (WAL framing + the boot integrity-check guarantee a consistent open). A normal process exit or
daemon restart loses nothing (the WAL is intact). Operators wanting a zero-loss window can raise
`synchronous=FULL` at a per-commit fsync cost; Phase 2 keeps `NORMAL` as the default (the activity log +
the Phase-1 write-intent journal + the git↔SQLite merge reconcile recover any interrupted operation on the
next boot). Take periodic backups via the WAL-safe backup entry point for point-in-time recovery.
