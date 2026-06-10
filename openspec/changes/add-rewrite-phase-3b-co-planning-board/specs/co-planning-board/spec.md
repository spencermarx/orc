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

### Requirement: Planning input modes — Draft, Extend, Review
The board SHALL honor the goal's planning input (design spec §14): **Draft** (empty input → the board
composes from scratch), **Extend** (a rough direction/constraints → the board builds on it), **Review** (a
full pasted plan → the board critiques and gives feedback rather than authoring). The mode SHALL be
auto-detected from the input and carried to the members.

#### Scenario: Each input mode changes the board's behavior
- **WHEN** a goal is created with no plan input / a direction / a full pasted plan
- **THEN** the board respectively drafts from scratch / extends the direction / critiques the supplied plan

### Requirement: Deliberation always terminates and presents
Deliberation SHALL be **bounded and always terminate with a presented plan**, even under failure: if a
board member **stalls or dies** (per the deployed Phase-1 health policy), the Captain SHALL synthesize from
the **surviving** members (a Dead member is excluded, not retried forever); if the worker **cap** admits
only a subset of members at once, the board SHALL still converge over those that ran. The Plan phase SHALL
never hang on a member or on Capacity.

#### Scenario: A dead member or a capacity limit does not stall planning
- **WHEN** a board member goes Dead mid-deliberation, or the roster exceeds the worker cap
- **THEN** the Captain still synthesizes and presents a plan (from the surviving/admitted members), and the
  Plan phase does not hang

### Requirement: Planning-involvement gates surfacing; PLAN_REVIEW emission
The per-goal planning-involvement setting SHALL gate **surfacing**, not deliberation: when involvement is
**on** (or the hook is empty = always), presenting the plan SHALL `EmitCondition(PLAN_REVIEW)` (auto-
resolves on `PlanApproved`) and await Approve; when involvement is **off** (the YOLO path), the board
SHALL still deliberate and synthesize but proceed to Decompose **without** surfacing `PLAN_REVIEW`.

#### Scenario: Involve-me on surfaces PLAN_REVIEW; off auto-proceeds
- **WHEN** the plan is synthesized with planning-involvement on
- **THEN** `PLAN_REVIEW` is emitted and the board awaits Approve
- **AND** with involvement off, the board proceeds to Decompose without a `PLAN_REVIEW` pause

### Requirement: The co-planning loop with internal decomposition
Presenting SHALL yield a `plan.md` + `plan.json` companion pair plus flagged decision points. **Feedback —
by conversation OR by editing `plan.md` directly — SHALL re-spin the same board** (members re-deliberate;
the Captain re-synthesizes; `plan.json` re-syncs), and a feedback round SHALL **not** resolve the open
`PLAN_REVIEW` (only **Approve** triggers `PlanApproved`). **Approve** SHALL hand off to **internal bead
decomposition driven by `plan.json`** (`CreateBead` / `AddBeadDependency`) → Dispatch (3a). The user never
edits a bead graph.

#### Scenario: Feedback (incl. direct plan.md edit) re-spins; the open PLAN_REVIEW persists until Approve
- **WHEN** the user sends conversational feedback or edits `plan.md` directly
- **THEN** the same board re-deliberates and re-presents (re-syncing `plan.json`), and the open `PLAN_REVIEW`
  is **not** resolved
- **AND** only on **Approve** is `PLAN_REVIEW` resolved (`PlanApproved`) and `plan.json` drives the internal decomposition

### Requirement: The board is re-entrant on re-plan
The board SHALL be **re-entrant**: when a plan-review gate fires again, or a `PLAN_INVALIDATED` arises
mid-build (the goal returns to the Plan phase), the **same board surface/loop** SHALL be re-entered and,
on re-approval, re-run decomposition. The board SHALL emit `EmitCondition(PLAN_INVALIDATED)` when a plan is
invalidated by new information (FYI; auto-resolves on `Replanned`).

#### Scenario: A mid-build plan invalidation re-enters the board
- **WHEN** new information invalidates the plan mid-build
- **THEN** `PLAN_INVALIDATED` is emitted, the goal returns to Plan, the same board re-deliberates, and
  re-approval re-runs decomposition
