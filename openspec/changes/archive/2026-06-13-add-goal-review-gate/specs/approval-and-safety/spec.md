## ADDED Requirements

### Requirement: Gates are data, durable, with one release discipline
Withheld gates SHALL be modeled **as durable data, mirroring conditions-as-data**: one
**`withheld (GateKind, EntityRef)`** collection — `GateKind = Dispatch | Merge | GoalReview | Delivery`
(the Plan withhold is 3b's to wire; 3c consults this shape for budget, adding no boolean) — **persisted as
an authoritative record through the transactional command seam** (`WithholdGate`/`ReleaseGate`
entity-commands with paired activity events; companion `*Tag`+`ALL`), replacing the two in-memory gate
booleans (`awaiting_merge_approval`, `delivery_pending`) in the same change (direct cutover). A withheld
gate therefore **survives a daemon restart** — the durable record `add-restart-and-resume-continuity`
rebuilds from (today the merge withhold is an in-memory bool with no condition/event/column: post-restart
the bead is stuck in Reviewing and `Approve` no-ops). At most **one** withheld gate per entity is an
enforced invariant.

#### Scenario: A withheld merge gate survives restart and releases
- **WHEN** a bead's merge is withheld (Interactive) and the daemon restarts
- **THEN** the rebuilt state still withholds the gate (from the durable record) and `Approve{on=bead}`
  releases it — the bead is never stranded in Reviewing with a no-op release

### Requirement: The dispatch gate is wired and the release resolves the paired condition
`ready()` SHALL consult the **dispatch gate** (`gates.dispatch`, default Ask — withholding via the same
`withheld` discipline before launching) — closing the deployed "Approve dispatch" requirement that is
currently unimplemented on the live path. The **generic release** (`EngineEvent::Approve{on}`, produced by
the deployed wire command) SHALL release the matching withheld gate **and resolve the gate's paired open
condition** via its descriptor's `AutoResolveTrigger` (fixing the deployed leak where the open `DELIVERY`
condition is never resolved; the same applies to `GOAL_REVIEW`/`GoalReviewApproved`). The involve-gate
lookup SHALL be one exhaustive **`involve_gate(moment)`** accessor (no per-moment match arms).

#### Scenario: Dispatch can be gated; releasing closes the condition
- **WHEN** an Interactive project has a ready bead with `gates.dispatch = Ask`, and separately a delivery
  gate is released
- **THEN** dispatch withholds (no launch) until `Approve{on}` releases it, and the released delivery
  gate's open `DELIVERY` condition is resolved via `DeliveryConfirmed` — no condition leaks open after its
  gate clears
