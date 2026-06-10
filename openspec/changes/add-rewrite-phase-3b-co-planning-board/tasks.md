# Tasks — Phase 3b: Co-planning Architecture Board

> Builds on `add-rewrite-phase-3a-orchestration-core` (the lifecycle fold's Plan phase invokes the board)
> and the Phase-1 supervisor launch path. Genuine multi-agent deliberation (decision b, full scope). Pure
> fold for the board logic; member sub-sessions + artifacts are edge effects. Real collaborators +
> `fake-agent` cassettes (deterministic per-member output) + virtualized `Clock`; no sleeps.

## 1. Board roster + member sub-sessions
- [ ] 1.1 Model the **roster as data** (default: Lead Architect, Principal Eng ×2, Security, Data); each entry carries its **discipline persona** (distinct personas under the shared `BoardMember` role).
- [ ] 1.2 On entering the **Plan phase**, launch each roster member as a real agent sub-session (`Launch{inhabits=goal}`, role `BoardMember`, member persona) — board members count against the worker cap (3a).
- [ ] 1.3 User-manageable roster: **remove / add / describe** a role (a described role is fleshed out); the configured roster determines which member sub-sessions launch.

## 2. Planning input modes
- [ ] 2.1 Auto-detect and honor the **Draft / Extend / Review** modes (§14): empty → compose; a direction → extend; a pasted full plan → critique. Carry the mode to the members. (Deployed `CreateGoal` carries no plan-seed — deliver the seed via `SendPrompt`/persona at member launch; settle the carrier in the t-spec.)

## 3. Deliberation → consensus (always terminates)
- [ ] 3.1 The **deliberation/convergence** protocol: members deliberate (critique/exchange); the **Captain** (goal orchestrator) synthesizes the converged result — no new role. Bounded; always **terminates** and presents.
- [ ] 3.2 **Termination under failure**: a member that stalls/dies (Phase-1 health) is excluded (not retried forever) and the Captain synthesizes from survivors; if the worker **cap** admits only a subset, the board still converges over those that ran. The Plan phase never hangs on a member or on Capacity. Cassette tests for the dead-member + over-cap cases.

## 4. Plan artifacts + involvement gate
- [ ] 4.1 Produce the **`plan.md` + `plan.json`** companion pair + flagged **decision points**; `plan.json` is the structured carrier that drives decomposition.
- [ ] 4.2 **Involvement gates surfacing, not deliberation**: involve-me on (or empty=always) → present + `EmitCondition(PLAN_REVIEW)` (auto-resolves on `PlanApproved`) + await Approve; involve-me off (YOLO) → deliberate + synthesize, proceed to Decompose **without** surfacing PLAN_REVIEW.

## 5. The co-planning loop + re-entry
- [ ] 5.1 **Feedback re-spins the same board** — by conversation **or by editing `plan.md` directly** (members re-deliberate, Captain re-synthesizes, `plan.json` re-syncs); a feedback round does **not** resolve the open `PLAN_REVIEW`.
- [ ] 5.2 **Approve → internal decomposition driven by `plan.json`** (`CreateBead`/`AddBeadDependency`) → hand to Dispatch (3a); the user never edits a bead graph; Approve resolves `PLAN_REVIEW` via `PlanApproved`.
- [ ] 5.3 **Re-entrancy**: a re-fired plan-review gate, or a mid-build `PLAN_INVALIDATED` (goal returns to Plan), re-enters the **same** board; the board emits `EmitCondition(PLAN_INVALIDATED)` (FYI, auto-resolves on `Replanned`) on a plan invalidated by new info.

## 6. Wire + validation
- [ ] 6.1 Any new wire variants (board state / deliberation / plan-input mode) with companion `*Tag` + `ALL`; regenerate `ts-rs`; drift + round-trip + `never`-default gates green.
- [ ] 6.2 `openspec validate add-rewrite-phase-3b-co-planning-board --strict`; `cargo fmt --check` + `clippy -D warnings`; all Rust + TS lanes + gates green.
- [ ] 6.3 Add a numbered ADR for the board deliberation/state machine to the §17 register and link the now-deployed 3b spec.
