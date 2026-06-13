# daemon-resilience Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-1-supervision. Update Purpose after archive.
## Requirements
### Requirement: Boot sequence rebuilds liveness from durable signals
On start the daemon SHALL extend the walking-skeleton boot reconcile (migrate → reconcile against the live
tmux fleet → resume, which rediscovers identity from pane `@orc_*` metadata) by additionally rebuilding
each agent's **liveness** from durable signals (the `pipe-pane` log + pane death/metadata). It SHALL NOT
infer liveness from a single fresh capture.

#### Scenario: Boot rebuilds liveness from durable state
- **WHEN** the daemon starts with agents already running in the tmux server
- **THEN** after the walking-skeleton identity reconcile, it rebuilds each agent's liveness from its
  durable log, not from one momentary capture

### Requirement: Observation resumes after restart without loss or duplication
Building on the walking-skeleton's identity re-discovery, a daemon restart SHALL resume **observation** of
every re-discovered agent exactly once, rebuilding each agent's liveness from its durable signals with no
lost or duplicated liveness state.

#### Scenario: Observation resumes for each agent once
- **WHEN** the daemon is restarted while multiple agents are alive
- **THEN** each agent's observation resumes exactly once from its durable signals, with no duplicate and
  no loss

### Requirement: Per-agent fault isolation
A wedged, hung, or misbehaving pane SHALL NOT stall the daemon or block observation/supervision of other
agents.

#### Scenario: One hung agent does not block the fleet
- **WHEN** one agent's pane hangs
- **THEN** the daemon and every other agent continue to be observed and driven normally

### Requirement: Transcript-gap recovery
Output produced while the daemon was down SHALL be recovered from the durable log on reconnect, so the
observed transcript has no gap across a daemon restart.

#### Scenario: Downtime output is recovered
- **WHEN** an agent emits output during a daemon outage and the daemon then restarts
- **THEN** the recovered transcript includes that output with no gap

### Requirement: Boot rebuilds the orchestration state and reconciles it with the live fleet
The daemon SHALL **reconstruct** the orchestration fold state before resuming supervision or consuming any
agent signal — in the boot slot *migrate-write → integrity → rebuild-read → **hydrate-orchestration** →
resume* — by **hydration from the durable system of record**: the authoritative write-model columns
(projects/goals/beads, the bead and goal review rounds, the withheld-gate records, `merged_sha`, provision
identity), the open `condition` rows, the `run_binding` table (including `bound_round`,
`verdict_produced`, and its `role`), the reconciled `merge_intent` journal, and each project's
re-resolved config — **not** by replaying the activity log through the live fold (replay re-emits effects
under fresh idempotency keys; the log is the audit/WS-delta record, not the rebuild input). The fold stays
pure: hydration is data at the edge.

It SHALL then **reconcile** the reconstructed state against the rediscovered tmux fleet before any
`EvaluateReady`: a live run bound to an entity restores that entity's in-flight posture (a dispatched/
assigned engineer — completing an assignment lost to the spawn/assign crash window; a conflict-resolver; a
reviewer; a captain), so a second worker is **never launched onto work a live worker already inhabits**;
dispatched-but-unprovisioned work is re-provisioned or escalated; a reviewer run whose verdict was claimed
(`verdict_produced=1`) but whose outcome is absent from the write model is surfaced as an **ESCALATION**,
never silently dropped. Where a field's durable record is owned by `add-goal-review-gate` (the withheld
gates; the goal-review round), this rebuild **consumes** that record and SHALL NOT ship its scenarios
before it exists. Board deliberation state is not rebuilt — a restart mid-deliberation re-enters Plan
(3b's recovery contract).

#### Scenario: A mid-goal restart strands nothing and double-launches nothing
- **WHEN** the daemon restarts while a goal has a live dispatched engineer (whose `BeadAssigned` was lost
  to the crash window), a bead mid-review with a claimed-but-unapplied verdict, a withheld merge gate, and
  a dispatched-but-unprovisioned bead
- **THEN** after hydration + fleet reconcile: the live engineer's bead is dispatched/assigned (no second
  launch onto it), the claimed-but-unapplied verdict surfaces as an ESCALATION, the merge gate is still
  withheld and releasable (from M2's durable record), the unprovisioned bead is re-provisioned, reviews
  continue at their durable rounds, and the subsequent per-project `EvaluateReady` resumes the wave with
  no lost or duplicated effects

#### Scenario: Hydration equals the live fold
- **WHEN** a scenario is run live and the daemon is then restarted
- **THEN** the hydrated orchestration state equals the pre-restart fold state (the rebuild==live
  equivalence property, mirroring read-projections' rebuild==incremental)

