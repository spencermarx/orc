# approval-and-safety Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-3a-orchestration-core. Update Purpose after archive.
## Requirements
### Requirement: Approval gates honor the autonomy posture
The two binary gates — **Approve dispatch** and **Approve merge** — SHALL consult the per-project autonomy
posture: **Interactive** pauses for a human (emitting the relevant condition), **YOLO** auto-proceeds (and
maps to the harness's auto-accept flag). Planning involvement is chosen **per goal**.

#### Scenario: YOLO auto-proceeds where Interactive would pause
- **WHEN** an approved bead is ready to merge under a YOLO project
- **THEN** the merge proceeds without a human gate
- **AND** under an Interactive project the same point pauses and surfaces an approval condition

### Requirement: The non-bypassable hard safety net
Regardless of posture (including YOLO), the engine SHALL **always escalate** on: a blocked worker that
cannot self-resolve, review rounds exhausted, a conflict the resolver cannot settle, an out-of-scope
discovery, a question, or a **Dead** (respawn-exhausted) worker — by emitting the appropriate
`ESCALATION`/`QUESTION`/`BLOCKED` condition. The safety net is the **single engine chokepoint** for
escalation and SHALL NOT be bypassable by any posture or config. (Budget-cap escalation also enters
through this chokepoint — via the `BudgetExceeded` fact the engine ingests from cost, 3c — so there is no
second escalation path.)

#### Scenario: YOLO does not suppress the safety net
- **WHEN** a worker reports `Blocked` (or rounds are exhausted, a conflict is unsettled, or a worker is Dead) under a YOLO project
- **THEN** the engine still emits the escalation/blocked condition — YOLO never suppresses it

### Requirement: Halt is honored; Dead escalates and is never auto-torn-down
A user `Halt` SHALL interrupt a run (reap it) **without destroying its worktree** (uncommitted work is
preserved). A `Dead` worker (respawns exhausted, per the deployed health policy) SHALL be **escalated**
(`EmitCondition(ESCALATION)`) and SHALL NEVER be auto-torn-down.

#### Scenario: Dead escalates, worktree preserved
- **WHEN** a worker is marked Dead (respawns exhausted)
- **THEN** the engine emits an `ESCALATION` and leaves the worktree intact (no auto-teardown)

### Requirement: Per-goal planning and delivery involvement gates
The engine SHALL evaluate the per-goal **involve-me** natural-language gates (involve me in plan /
delivery) at the plan and delivery moments: when involvement is requested it pauses and emits
`PLAN_REVIEW` / `DELIVERY`; an **empty** hook means "always involve" (the v1 default). These NL gates are
routed, not parsed (control-plane).

#### Scenario: The plan-involvement gate pauses for review; empty = always
- **WHEN** a goal's plan is ready and the involve-me-in-plan hook requests involvement (or is empty)
- **THEN** the engine emits `PLAN_REVIEW` and waits for approval before Decompose
- **AND** when the hook explicitly opts out, the plan proceeds without a `PLAN_REVIEW` pause

