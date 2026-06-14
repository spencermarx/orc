# Change: Co-planning Architecture Board (Phase 3b)

## Why

The co-planning **Architecture Board** is the novel, highest-risk piece of the orchestration brain — and
it is built the **right way: genuine multi-agent deliberation** (review decision (b), full scope, no
shortcut). Each board role (Lead Architect, Principal Eng ×2, Security, Data, plus user-added roles) runs
as a real agent sub-session; the members deliberate and **converge to consensus**, then present a
synthesized plan the user can shape. This is the Plan-phase face of the Goal screen (design spec §16).

*(Phase 3 was split per review decision (a); this builds on the `add-rewrite-phase-3a-orchestration-core`
lifecycle fold — the Plan phase invokes the board. `cost` is `add-rewrite-phase-3c-cost`.)*

## What Changes

(Re-grounded against the post-M1/M2/continuity deployed code: the roster type, `PersonaRef::Named`, the
`involve_for_moment(Plan)` gate + PLAN_REVIEW emission, the `FoundKind::PlanIssue`→PLAN_INVALIDATED
re-entry, and `CreateBead{description,acceptance_criteria}` are **already deployed** — 3b consumes/threads
them. The key correction: the PLAN gate becomes a **durable `GateKind::Plan` withhold** on M2's deployed
gates-as-data, not the pre-M2 condition-only path.)

- **ADD `co-planning-board`** — (1) **genuine multi-agent deliberation**: roster members run as
  `BoardMember` agent sub-sessions on the deployed live launch path (role recorded in `run_binding.role`,
  persona via the deployed `PersonaRef::Named`); the **Captain** (an agent) synthesizes their transcript
  output — **no new `DomainSignal` arm**; (2) the roster (deployed type) with a **3b-owned default-five
  fallback** (the resolved roster defaults empty) + the **four authored member personas**; (3) **Draft /
  Extend / Critique** modes (seed delivered to members); (4) **always-terminating** one-critique-round
  deliberation, with **board members counted against the worker cap** (the deployed cap is bead-centric —
  3b extends it); (5) the **PLAN gate as a durable `GateKind::Plan` withhold** (presents → if
  `involve_for_moment(Plan)` pauses, withhold; the generic `Approve` release resolves the paired
  `PLAN_REVIEW`; **delete** the bespoke condition-only/`PlanApproved` path); (6) the **co-planning loop**:
  `plan.json` is the versioned value, `plan.md` a rendering; feedback (conversation **or** `PlanEdited`)
  re-spins → new version (does not release the gate); `Approve` carries the version → decomposition from
  exactly that version (`CreateBead` with real description/acceptance via the routed `bead_creation` hook);
  (7) **re-entrancy** (3b supplies the board response to the deployed PLAN_INVALIDATED re-entry); (8)
  **restart recovery** = reap members + re-enter Plan (no board-state persistence).

## Impact

- **New capability (spec):** `co-planning-board`. **Deployed spec touched:** `GateKind` gains **`Plan`**
  (`GATE_KINDS`→5, `paired_condition(Plan)=PlanReview`) on M2's gates-as-data — **no migration** (rides
  M2's `withheld_gate` table).
- **Already deployed — consume/thread, do NOT re-add:** the roster type (`BoardMember`/`ResolvedConfig.
  roster`); `PersonaRef::Named` + its resolution; `involve_for_moment(InvolveMoment::Plan)` + the involve
  gate; the `FoundKind::PlanIssue`→`PLAN_INVALIDATED`→`SetGoalPhase(Plan)` re-entry; `CreateBead`'s
  detail fields; the live launch path + `run_binding.role`.
- **3b-owned net-new:** `LaunchSpec::{None|Role|Roster}` (a direct-cutover migration of the deployed
  `launch_on_entry: Option<AgentRole>`); `GateKind::Plan` + its paired condition; `EngineCommand::
  PlanArtifact` + `EngineEvent::PlanEdited`; the default-five roster fallback + the four personas; the
  worker-cap accounting for goal-level board members; the **fold-decomposition pre-task** (split the
  ~1721-line `orchestration.rs` into `orchestration/{read_model, worker, review, dispatch, merge, delivery,
  gates, hydration, board}` — Fowler's call, now more warranted).
- **Depends on (all DEPLOYED):** `add-rewrite-phase-3a-orchestration-core`, `complete-live-execution-path`
  (live launch + `PersonaRef::Named` + bead detail), `add-config-resolution` (the roster slice),
  **`wire-agent-domain-signals`** (the member-output/observation channel), **`add-goal-review-gate`** (the
  gates-as-data + `GateKind` it extends), `add-restart-and-resume-continuity` (the reap-and-re-enter
  recovery + the cap/launch substrate). **Out of scope:** rendering the co-planning surface (Phase 4–5).
- **Decision (b) — RESOLVED (full multi-agent).** Genuine per-role sub-sessions that converge.
