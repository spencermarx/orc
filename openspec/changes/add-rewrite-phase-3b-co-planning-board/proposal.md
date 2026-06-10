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

- **ADD `co-planning-board`** — (1) **genuine multi-agent deliberation**: the roster members run as real
  agent sub-sessions (`Launch{inhabits=goal}`, role `BoardMember`, each carrying its discipline persona)
  that deliberate to consensus, with the **Captain** synthesizing the presented plan (no phantom role);
  (2) a **user-shapable roster** (remove/add/describe roles, persona-per-entry); (3) the **Draft / Extend /
  Review** planning input modes; (4) **always-terminating** deliberation (survives a member stall/death and
  a worker-cap subset — the Plan phase never hangs); (5) the **involve-me** gate (on → present +
  `EmitCondition(PLAN_REVIEW)`; off → auto-proceed unsurfaced); (6) the **co-planning loop**: present
  `plan.md` + `plan.json` + decision points → feedback (conversation **or direct `plan.md` edit**)
  **re-spins the same board** (PLAN_REVIEW persists until Approve) → Approve → **internal decomposition
  driven by `plan.json`** (`CreateBead`/`AddBeadDependency`); (7) **re-entrancy** on a re-fired gate or a
  mid-build `PLAN_INVALIDATED`.

## Impact

- **New capability (spec):** `co-planning-board`.
- **Extended implementation (under existing requirements — no deployed spec MODIFIED):** the orchestration
  fold's **Plan phase** (from 3a) invokes the board; launches **board-member agent sub-sessions** via the
  Phase-1 supervisor (`Launch{inhabits=goal}`, role `BoardMember`); produces the `plan.md`/`plan.json`
  companion artifacts + decision points; on Approve emits the Phase-2 decomposition commands. **Owns the
  emission of `PLAN_REVIEW`** (when planning-involvement is on; auto-resolves on `PlanApproved`) **and
  `PLAN_INVALIDATED`** (a plan invalidated by new info; auto-resolves on `Replanned`). May add wire
  variants for board state/deliberation/plan-input mode (companion `*Tag` + `ALL`; `ts-rs` + drift gate).
- **Depends on:** `add-rewrite-phase-3a-orchestration-core` (the lifecycle fold + the supervisor launch
  path). **Out of scope:** rendering the co-planning surface (Phase 4–5) — this is the headless board
  logic + artifacts.
- **Decision (b) — RESOLVED (full multi-agent).** Not a single planner presenting board-styled output:
  the board genuinely runs multiple agent sub-sessions that converge.
