# domain-model Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-0-foundation. Update Purpose after archive.
## Requirements
### Requirement: Single source-of-truth domain model
The domain model SHALL remain the single source of truth from which the wire protocol is generated, now
carrying **ten condition kinds** with their payloads (the soft-budget `BudgetAlert` FYI kind is added — see
`condition-lifecycle`), with the wire types regenerated from it via `ts-rs` under the drift gate. Every other
invariant of this requirement is unchanged; only the condition-kind count moves 9 → 10 (with its companion
`*Tag` + `ALL` and the matching `AutoResolveTrigger`).

#### Scenario: The tenth condition kind is part of the source model
- **WHEN** the domain model and the generated wire types are inspected
- **THEN** `ConditionKind` carries ten kinds (including `BudgetAlert`) with a complete companion tag set, and
  the wire types are regenerated from the model with no drift

### Requirement: Illegal states are unrepresentable
The domain model SHALL use discriminated unions with exhaustive matching (no catch-all default), and the
legal combinations of run-state and domain-status SHALL be enumerated such that an illegal combination is
either unrepresentable in the type system or rejected by a validating constructor.

#### Scenario: Illegal run-state/status combination rejected
- **WHEN** code attempts to construct an entity in an illegal run-state × domain-status combination
- **THEN** the attempt is a compile error or is rejected by the validating constructor at the boundary

#### Scenario: Exhaustive matching enforced
- **WHEN** a new variant is added to a domain union
- **THEN** every exhaustive `match` over that union fails to compile until the new variant is handled

### Requirement: Data-driven conditions and phases
Conditions and lifecycle phases SHALL remain expressed as **data-driven descriptors**, not scattered
conditionals: the **ten conditions** SHALL each be a descriptor declaring its `needs_you`, routing, and
auto-resolve trigger, and the phases a descriptor list. `needs_you` (actionability) and **`routing`
(surface placement) SHALL be orthogonal typed axes** — `Routing` is a **three-variant enum
`Inbox | InboxNotice | Ambient`** declared per descriptor, with the single total invariant
`needs_you == Yes ⟹ routing == Inbox` (not a biconditional). Adding `BudgetAlert` SHALL be a new descriptor
(`needs_you = Fyi`, `routing = InboxNotice`, `BudgetAlertCleared` trigger) — a data addition, not a new code
branch — and the exhaustiveness tests over the descriptor table SHALL advance to ten.

#### Scenario: BudgetAlert is added as a descriptor, not a branch
- **WHEN** the soft budget alert is introduced
- **THEN** it appears as one more entry in the condition-descriptor table (declaring its needs-you/routing/
  auto-resolve), the exhaustive match over `ConditionKind` compiles with the tenth arm, and no bespoke
  conditional is added outside the descriptor model

### Requirement: Parametric supervised-worker protocol
The supervision protocol between an engineer and its captain SHALL be the same parametric definition as the
protocol between a captain and its project, modeled once and instantiated per tier.

#### Scenario: One protocol, two tiers
- **WHEN** the supervised-worker protocol changes
- **THEN** the change applies to both the engineer↔captain and captain↔project tiers from a single definition

### Requirement: Projects carry a repository location
A `Project` SHALL carry the location of the git repository it orchestrates — a **`repo_path`** (the
repository root), a **`worktree_root`** (where per-bead worktrees are provisioned), and a
**`default_branch`** (the base goal branches fork from; default `main`) — set at `CreateProject`, carried
on the `ProjectCreated` event, and surfaced in `ProjectView`. The reserved seeded **system project**
(`proj-system`, never orchestrated) is exempt: its repo location is nullable.

#### Scenario: A created project carries its repo location end to end
- **WHEN** a project is created via `CreateProject` with `repo_path`, `worktree_root`, `default_branch`
- **THEN** the `ProjectCreated` event carries them, the `Project` write model + `ProjectView` persist them,
  and they are available to construct the git topology
- **AND** the seeded system project has nullable repo columns and is never git-executed

### Requirement: Beads carry their work detail
A `Bead` SHALL carry, beyond its `title`, a **`description`** and **`acceptance_criteria`** — set at
`CreateBead` (by the board's decomposition, 3b), carried on the `BeadCreated` event, surfaced in
`BeadView`, and stored in the engine's bead projection so the dispatch brief composes the full spec.

#### Scenario: A created bead carries its detail end to end
- **WHEN** a bead is created via `CreateBead` with a `description` and `acceptance_criteria`
- **THEN** the `BeadCreated` event carries them, the `Bead` write model + `BeadView` persist them, and the
  dispatch brief composes them with the goal context and the routed assignment hook

### Requirement: Bead branch and worktree — the rule generates, the record is authoritative
A bead's git **branch** and **worktree path** SHALL be generated by the deterministic rule (branch
`orc/bead/<bead_id>` off the goal branch; worktree `<worktree_root>/<bead_id>`, one shared helper) and
**persisted on the bead row at provision time** (written in the same transaction that records the
provisioning git-op) — mirroring the deployed `goal.branch` column. The columns are **NULL until
provisioned** (a typed not-yet-provisioned state: merge-before-provision is unrepresentable); after
provisioning, **every** consumer (launch-cwd, ff-merge/rebase, the merge-intent journal, reconcile) reads
the **recorded** value, never recomputes — so a later change to the rule or to `worktree_root` can never
diverge an in-flight bead from its git reality.

#### Scenario: Provision records; everything after reads the record
- **WHEN** a bead's worktree+branch are provisioned
- **THEN** the resolved branch/worktree are recorded on the bead row in that transaction, and launch, merge,
  and reconcile all read the recorded value (a NULL record means not-yet-provisioned — no merge possible)

### Requirement: Goals carry their involve overrides
A `Goal` SHALL carry optional **per-goal involve overrides** (plan / goal-review / delivery involvement) —
set at `CreateGoal`, carried on `GoalCreated` — overriding the per-project config defaults where present
(the carrier the deployed "planning involvement is chosen per goal" requirement and the goal-review gate
consume).

#### Scenario: A per-goal override beats the project default
- **WHEN** a goal is created with an explicit involve override differing from the project config default
- **THEN** the goal's gates consult the override; absent an override, the project default applies

