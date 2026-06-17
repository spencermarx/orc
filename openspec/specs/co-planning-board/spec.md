# co-planning-board Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-3b-co-planning-board. Update Purpose after archive.
## Requirements
### Requirement: Genuine multi-agent board deliberation synthesized by the Captain
The Architecture Board SHALL be a **real multi-agent deliberation**, not a single planner styled as a
board. Each roster member SHALL run as its own agent sub-session on the **deployed live launch path**
(`AgentControl(Launch{inhabits=goal})`, role **`BoardMember`** — recorded in `run_binding.role`, carrying
the member's discipline persona via the deployed `PersonaRef::Named`). The members SHALL **deliberate** in
their panes; the **Captain** (the goal-orchestrator agent already inhabiting the goal) SHALL read their
output and **synthesize** the presented plan — synthesis is agent work (no new orchestrator role, no fold
synthesis). The user does not babysit the live debate.

#### Scenario: Members deliberate; the Captain synthesizes
- **WHEN** a goal enters the Plan phase with a non-empty roster
- **THEN** a `BoardMember` sub-session launches per roster entry (with its discipline persona), they
  deliberate, and the Captain synthesizes one plan that is presented

### Requirement: A user-shapable roster (deployed type) with a 3b-owned default
This change SHALL **consume** the already-deployed roster type (`BoardMember{name, persona}` on
`ResolvedConfig.roster`, parsed from `[board] roster`) — it defines no roster type. Because the resolved
roster **defaults to empty** when unconfigured, this change SHALL OWN a **built-in default roster** (Lead
Architect, Principal Eng ×2, Security, Data) applied when the resolved roster is empty, and SHALL **author
the four default member personas** under `personas/` (`lead-architect`, `principal-eng`, `security`,
`data` — 3a authored only engineer/captain/reviewer/scout/conflict-resolver). The roster is user-manageable
(remove/add/describe a role) by editing `[board] roster`; the configured roster determines which members launch.

#### Scenario: An unconfigured goal launches the default five; a described role joins
- **WHEN** a goal's project has no `[board] roster` configured
- **THEN** the built-in default five `BoardMember` sub-sessions launch (each with its authored persona)
- **AND** a user-described roster entry launches alongside/instead via its `PersonaRef::Named` persona

### Requirement: Planning input modes — Draft, Extend, Critique — with the seed delivered

The board SHALL honor the goal's planning input (design spec §14): **Draft** (empty → compose from
scratch), **Extend** (a direction → build on it), **Critique** (a full pasted plan → critique rather than
author; renamed from "Review" so it does not collide with the lifecycle Review phase). The planning input
SHALL be the goal's **dedicated `planning_seed`** (carried on `CreateGoal`/`GoalCreated`, persisted on the
goal row) — **not** the goal's display `name`: the deployed `launch_roster` read of the goal name as the
seed is **deleted** (direct cutover), so a multi-paragraph pasted plan reaches the board intact and a short
name is never mistaken for a plan. The mode SHALL be **auto-detected at the edge** from the `planning_seed`
(an imperative-shell heuristic; `PlanMode` is not carried on the wire — the wire carries the input, the
edge derives the mode in one place), and the **seed delivered to each launched member** (via the launch
prompt/persona seed) so Extend/Critique receive their input rather than deliberating blind. Whether the
board pauses for the user (co-plan vs autonomous) SHALL remain governed by the deployed
`InvolveOverrides.plan` (`Always` = shape-with-me) — **no new co-plan toggle is added** (it would duplicate
that decision).

#### Scenario: Each mode changes behavior and the full seed reaches the members

- **WHEN** a goal is created with no `planning_seed` / a direction / a pasted plan (the name a short label
  in every case)
- **THEN** the board respectively drafts / extends / critiques, the auto-detected mode keys off the
  `planning_seed` (not the name), and the full direction or pasted plan is delivered to each launched member
  at launch — never the goal name in its place

### Requirement: One bounded critique round; always terminates; members count against the worker cap
The deliberation protocol SHALL be the **simplest bounded shape**: members produce positions → **one
structured critique round** → the **Captain synthesizes** (richer deliberation is a later evidence-driven
extension, not 3b scope). It SHALL **always terminate with a presented plan**, even under failure: a member
that stalls/dies (deployed Phase-1 health) is excluded (the Captain synthesizes from survivors); if the
worker cap admits only a subset, the board converges over those that ran. **Board members count against
the per-project worker cap** — since the deployed cap counts *beads*, this change SHALL extend the active
count to include live goal-inhabiting `BoardMember` runs (or define an explicit board-concurrency bound),
so the cap-subset behavior the spec promises has a real mechanism. The Plan phase never hangs on a member
or on Capacity. *(Test honesty: cassette tests assert termination/exclusion/bounded-rounds/artifacts;
convergence quality is the gated real-CLI lane's.)*

#### Scenario: A dead member or a capacity limit does not stall planning
- **WHEN** a board member goes Dead mid-deliberation, or the roster exceeds the worker cap
- **THEN** the Captain synthesizes from the surviving/admitted members after the one critique round, the
  Plan phase does not hang, and the board members were counted against the cap

### Requirement: The board plugs in as typed data, not bespoke branches
The board SHALL plug into the lifecycle as **data + typed effects**, preserving "no per-phase branching":
the deployed phase descriptor's `launch_on_entry: Option<AgentRole>` becomes **`LaunchSpec::{None |
Role(AgentRole) | Roster}`** (a direct-cutover migration of the two existing call sites — Investigate→
`Role(Scout)`, Review→`Role(Reviewer)`; Plan→`Roster`); plan artifacts are written via a typed
**`EngineCommand::PlanArtifact{goal, plan}`** edge effect (sibling of `Git(GitOp)` — no file I/O in the
fold); a direct plan edit reaches the fold as a typed **`EngineEvent::PlanEdited{goal}`** from a named edge
producer.

#### Scenario: The board launch + artifacts flow through typed seams
- **WHEN** a goal enters Plan and later the user edits the plan directly
- **THEN** the roster launch comes from `LaunchSpec::Roster` (no `if phase == Plan` branch), the plan is
  written by the edge executing `PlanArtifact`, and the edit arrives as `PlanEdited` from its named producer

### Requirement: The plan gate is a durable GateKind::Plan withhold
The engine SHALL **withhold a `GateKind::Plan`** gate on the goal when the board **presents** the
synthesized plan (post-synthesis, not on bare Plan entry) and the deployed
**`involve_for_moment(InvolveMoment::Plan, …)`** gate pauses — the **durable, restart-surviving** mechanism M2 established (M2 reserved the Plan
withhold for 3b). `GateKind` gains **`Plan`** (`GATE_KINDS` → 5; `paired_condition(Plan) = PlanReview`, so
the withhold surfaces the deployed `PLAN_REVIEW` condition and the **generic `Approve{on}` release resolves
it** — no bespoke `PlanApproved` event/trigger; the deployed condition-only Plan-entry emit is **deleted**,
direct cutover). The withhold rides M2's existing `withheld_gate` table — **no new migration**. When the
involve gate does not pause (YOLO), the board proceeds to Decompose with no withhold.

#### Scenario: Involve-on withholds the durable Plan gate; off proceeds
- **WHEN** the board presents with planning involvement on
- **THEN** a `GateKind::Plan` gate is withheld on the goal (surfacing `PLAN_REVIEW`), it survives a daemon
  restart (M2's durable record), and only `Approve` releases it
- **AND** with involvement off, the board proceeds to Decompose with no Plan withhold

### Requirement: The co-planning loop — one versioned plan value; Approve releases the gate by version
`plan.json` SHALL be THE plan (a versioned value); `plan.md` is a **deterministic rendering** regenerated
at each present (only `render(value)` — no re-sync twins). Feedback — conversational **or** a direct
`plan.md` edit (`PlanEdited`) — SHALL re-spin the same board into a **new plan version** (both artifacts
re-emit) and SHALL **not** release the withheld Plan gate. **`Approve{on=goal}` SHALL carry the plan
version it approves** (a stale-version Approve is rejected); on release it resolves `PLAN_REVIEW` (via the
gate's paired condition) and drives **internal decomposition from exactly that version** — emitting
`CreateBead{description, acceptance_criteria}` (authored from `plan.json` via the routed
**`bead_creation`** hook, not the deployed empty-acceptance fold helper) + `AddBeadDependency` → Dispatch.
The user never edits a bead graph.

#### Scenario: Feedback re-spins; Approve names the version and decomposes
- **WHEN** the user edits `plan.md` then sends `Approve`
- **THEN** the edit re-deliberates into version N+1 (md re-rendered), an Approve naming N is rejected as
  stale, and an Approve naming N+1 releases the Plan gate, resolves `PLAN_REVIEW`, and decomposes from
  exactly version N+1 (beads carry real description/acceptance from the routed hook)

### Requirement: The board is re-entrant on re-plan
The board SHALL be **re-entrant**: the deployed `FoundKind::PlanIssue` discovery already emits
`PLAN_INVALIDATED` and returns the goal to Plan (3a) — 3b SHALL supply the **board response** to that
re-entry (the same launch + deliberate + present + gate loop), and a re-fired plan-review gate likewise
re-enters. On re-approval it re-runs decomposition. (`PLAN_INVALIDATED` auto-resolves on the deployed
`Replanned` trigger.)

#### Scenario: A mid-build plan invalidation re-enters the board
- **WHEN** `PLAN_INVALIDATED` is emitted mid-build (the goal returns to Plan)
- **THEN** the same board re-launches and re-deliberates, and re-approval re-runs decomposition

### Requirement: Plan artifacts live at a stable project-relative goal path
The `plan.md` + `plan.json` pair SHALL live at a **stable project-relative per-goal path**
(`{project}/.orc/goals/<goal_id>/`) — decoupled from a worktree (the Plan phase runs before any bead/
worktree exists) — so re-spin, direct-edit, and re-entry read/write the **same** location. The plan
representation SHALL be **Orc-native**; any external planning tool is an optional routed NL hook, never a
required format.

#### Scenario: One stable location across the loop, no goal worktree
- **WHEN** the board presents, the user edits `plan.md`, and a later re-entry occurs
- **THEN** all read/write `{project}/.orc/goals/<goal_id>/plan.{md,json}` (no goal worktree), and
  `plan.json` drives decomposition

### Requirement: A restart during deliberation re-enters Plan (board state is not persisted)
Board deliberation state SHALL NOT be persisted: a daemon restart mid-deliberation SHALL **reap the live
`BoardMember` runs** (rediscovered via `run_binding.role`, restoring no posture — unlike a reviewer they
hold no durable verdict) and, because the goal is durably in `phase=Plan`, **re-enter Plan** and
re-deliberate (continuity's recovery contract; continuity rebuilds everything *but* board state). This
keeps the bounded-deliberation cheap-to-restart property and avoids modeling board-state continuity.

#### Scenario: Restart mid-deliberation reaps members and re-enters Plan
- **WHEN** the daemon restarts while board members are deliberating
- **THEN** the live `BoardMember` runs are reaped (no orphans), the goal (still `phase=Plan`) re-enters the
  board loop, and deliberation restarts — no board state was persisted

