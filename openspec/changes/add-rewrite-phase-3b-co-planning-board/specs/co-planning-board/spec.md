## ADDED Requirements

### Requirement: Genuine multi-agent board deliberation synthesized by the Captain
The Architecture Board SHALL be a **real multi-agent deliberation**, not a single planner styled as a
board. Each roster member (default: Lead Architect, Principal Eng ×2, Security, Data — plus any
user-added role) SHALL run as its own agent sub-session (`Launch{inhabits=goal}`, role `BoardMember`,
carrying the member's discipline persona). The members SHALL **deliberate and converge to consensus**; the
**Captain** (the goal orchestrator already inhabiting the goal) SHALL **synthesize** the converged
deliberation into the presented plan — no new orchestrator role is introduced. The user does not babysit
the live debate.

#### Scenario: Members deliberate; the Captain synthesizes the presented plan
- **WHEN** a goal enters the Plan phase with the default roster
- **THEN** five `BoardMember` sub-sessions are launched, they deliberate to consensus, and the Captain
  synthesizes one plan that is presented to the user

### Requirement: A user-shapable roster carrying per-member personas
The board roster SHALL be **user-manageable** (remove / add / describe a role), modeled as **data** where
each entry carries its **discipline persona** (so distinct members — Security vs Data — get distinct
personas despite sharing the `BoardMember` role). The configured roster determines which member
sub-sessions launch.

#### Scenario: A described role launches with its own persona
- **WHEN** the user adds a described role (e.g. "Accessibility") to the roster
- **THEN** the next deliberation launches a member sub-session for it with its discipline persona, alongside the defaults

### Requirement: Planning input modes — Draft, Extend, Critique
The board SHALL honor the goal's planning input (design spec §14): **Draft** (empty input → the board
composes from scratch), **Extend** (a rough direction/constraints → the board builds on it), **Critique**
(a full pasted plan → the board critiques and gives feedback rather than authoring; renamed from "Review"
so the word does not collide with the lifecycle Review phase). The mode SHALL be auto-detected from the
input and carried to the members.

#### Scenario: Each input mode changes the board's behavior
- **WHEN** a goal is created with no plan input / a direction / a full pasted plan
- **THEN** the board respectively drafts from scratch / extends the direction / critiques the supplied plan

### Requirement: Deliberation is one bounded critique round, and always terminates
The deliberation protocol SHALL be the **simplest bounded shape**: members produce positions, exchange
**one structured critique round**, then the **Captain synthesizes** — richer multi-round deliberation is a
later, evidence-driven extension, not Phase-3b scope. Deliberation SHALL **always terminate with a
presented plan**, even under failure: a member that **stalls or dies** (per the deployed Phase-1 health
policy) is excluded (not retried forever) and the Captain synthesizes from the survivors; if the worker
**cap** admits only a subset, the board converges over those that ran. The Plan phase SHALL never hang on
a member or on Capacity. (Test honesty: cassette tests assert **termination, exclusion, bounded rounds,
and artifact production** — convergence *quality* is only observable on the gated real-CLI lane.)

#### Scenario: A dead member or a capacity limit does not stall planning
- **WHEN** a board member goes Dead mid-deliberation, or the roster exceeds the worker cap
- **THEN** the Captain still synthesizes and presents a plan (from the surviving/admitted members) after
  the one critique round, and the Plan phase does not hang

### Requirement: The board's launch and artifacts are typed engine data, not bespoke branches
The board SHALL plug into the lifecycle as **data and typed effects**, preserving the deployed
"no per-phase branching" requirement: the phase descriptor's launch field becomes
**`LaunchSpec::{None | Role(AgentRole) | Roster}`** (the Plan phase carries `Roster` — launching N members
stays phase *data*); plan artifacts are written via a typed **`EngineCommand::PlanArtifact{goal, plan}`**
effect executed at the edge (sibling of `Git(GitOp)` — no file I/O in the fold); and a direct plan edit
reaches the fold as a typed **`EngineEvent::PlanEdited{goal}`** with a named edge producer.

#### Scenario: The board launch and artifacts flow through typed seams
- **WHEN** a goal enters the Plan phase and later the user edits the plan directly
- **THEN** the roster launch comes from the phase descriptor's `LaunchSpec::Roster` (no `if phase == Plan`
  branch), the presented plan is written by the edge executing `PlanArtifact`, and the edit arrives as
  `PlanEdited` from its named producer

### Requirement: Planning-involvement gates surfacing; PLAN_REVIEW emission
The per-goal planning-involvement setting SHALL gate **surfacing**, not deliberation: when involvement is
**on** (or the hook is empty = always), presenting the plan SHALL `EmitCondition(PLAN_REVIEW)` (auto-
resolves on `PlanApproved`) and await Approve; when involvement is **off** (the YOLO path), the board
SHALL still deliberate and synthesize but proceed to Decompose **without** surfacing `PLAN_REVIEW`.

#### Scenario: Involve-me on surfaces PLAN_REVIEW; off auto-proceeds
- **WHEN** the plan is synthesized with planning-involvement on
- **THEN** `PLAN_REVIEW` is emitted and the board awaits Approve
- **AND** with involvement off, the board proceeds to Decompose without a `PLAN_REVIEW` pause

### Requirement: The co-planning loop — the plan is one value; Approve approves a version
The plan SHALL be **one versioned value**: `plan.json` is THE plan; `plan.md` is a **deterministic
rendering of it**, regenerated at every present — no "re-sync" obligation exists because there is only
`render(value)` (no complected twins). A **direct `plan.md` edit is input, never the plan**: it feeds
re-deliberation (members re-deliberate, the Captain synthesizes a **new plan version**, both artifacts
re-emit). Feedback — conversational or direct-edit — SHALL **not** resolve the open `PLAN_REVIEW`.
**Approve SHALL carry the plan version/hash it approves** (approval of a *value*, closing the
edit/approve race: an Approve naming a superseded version is rejected); on Approve, decomposition SHALL be
driven by **exactly the approved `plan.json` version** (`CreateBead` with
`description`/`acceptance_criteria` / `AddBeadDependency`) → Dispatch (3a). The user never edits a bead
graph. Presenting includes the flagged decision points.

#### Scenario: One value, rendered; Approve names the version
- **WHEN** the user edits `plan.md` directly and then sends Approve
- **THEN** the edit re-deliberates into plan version N+1 (md re-rendered from it), an Approve naming
  version N is rejected as stale, and an Approve naming N+1 resolves `PLAN_REVIEW` and decomposes from
  exactly that version

### Requirement: The board is re-entrant on re-plan
The board SHALL be **re-entrant**: when a plan-review gate fires again, or a `PLAN_INVALIDATED` arises
mid-build (the goal returns to the Plan phase), the **same board surface/loop** SHALL be re-entered and,
on re-approval, re-run decomposition. The board SHALL emit `EmitCondition(PLAN_INVALIDATED)` when a plan is
invalidated by new information (FYI; auto-resolves on `Replanned`).

#### Scenario: A mid-build plan invalidation re-enters the board
- **WHEN** new information invalidates the plan mid-build
- **THEN** `PLAN_INVALIDATED` is emitted, the goal returns to Plan, the same board re-deliberates, and
  re-approval re-runs decomposition

### Requirement: Plan artifacts live at a stable project-relative goal path in an Orc-native format
The `plan.md` + `plan.json` companion pair SHALL live at a **stable, project-relative per-goal path**
(`{project}/.orc/goals/<goal_id>/`) — **decoupled from a checked-out worktree**, since the Plan phase runs
**before any bead/worktree exists** — so re-spin, direct-edit, and re-entry all read/write the **same**
location and `plan.json` can drive decomposition deterministically. The plan representation SHALL be
**Orc-native**; any external planning tool is an optional NL-hook integration (routed, never coupled — the
control-plane stance), never a required format.

#### Scenario: The plan pair has one stable location across the loop, with no goal worktree
- **WHEN** the board presents (before any bead exists), the user edits `plan.md`, and a later re-entry occurs
- **THEN** all read/write the same `{project}/.orc/goals/<goal_id>/plan.md`/`plan.json` path (no goal
  worktree required), and `plan.json` (Orc-native) drives the decomposition

### Requirement: The planning input seed reaches the board members
The goal's **planning input** (Draft = none / Extend = a direction / Review = a pasted full plan) SHALL be
**delivered to the launched board members** (via the launch prompt / persona seed), so Extend and Review
modes actually receive their seed rather than deliberating blind.

#### Scenario: Extend/Review modes receive their seed
- **WHEN** a goal is created in Extend mode with a direction (or Review mode with a pasted plan)
- **THEN** that seed is delivered to the board members at launch, and they extend/critique it (not draft from scratch)
