# Tasks — Phase 3b: Co-planning Architecture Board

> Builds on `add-rewrite-phase-3a-orchestration-core`, `complete-live-execution-path` (bead detail, the
> launch seam's `PersonaRef`, the live command path), and `add-config-resolution` (the roster source).
> Genuine multi-agent deliberation — the **simplest bounded protocol** (one critique round → Captain
> synthesis). Pure fold for board logic; member launches + artifacts are typed edge effects. Real
> collaborators + `fake-agent` cassettes + virtualized `Clock`; no sleeps.

## 0. Pre-task: fold decomposition (board-mandated, BEFORE board logic lands)
- [ ] 0.1 Split `daemon/engine/src/orchestration.rs` into an `orchestration/` module of **per-aggregate sub-folds** (`board.rs`, `review.rs`, `dispatch.rs`, `delivery.rs`, …) composed behind the existing single `EngineEvent` ingress — no public-API change, no behavior change; the existing fold tests prove it. Each sub-fold gets its own test table.

## 1. Board roster + member sub-sessions
- [ ] 1.1 Model the **roster as data** (default: Lead Architect, Principal Eng ×2, Security, Data), sourced from `.orc/config` (the type is defined by `add-config-resolution`; the board consumes the resolved slice); each entry carries its discipline persona via the launch seam's **`PersonaRef::Named`**.
- [ ] 1.2 Extend the phase descriptor's launch field to **`LaunchSpec::{None|Role|Roster}`** — the Plan phase carries `Roster`; launching N members stays phase **data** (no `if phase == Plan` branch).
- [ ] 1.3 User-manageable roster: **remove / add / describe** a role (a described role is fleshed out); the configured roster determines the launches; members count against the worker cap.
- [ ] 1.4 **Author the default board-member personas** under `personas/` (`lead-architect`, `principal-eng`, `security`, `data`).

## 2. Planning input modes + seed delivery
- [ ] 2.1 Auto-detect and honor **Draft / Extend / Critique** (renamed from "Review" — no collision with the lifecycle phase): empty → compose; a direction → extend; a pasted plan → critique.
- [ ] 2.2 **Deliver the planning seed to the members** at launch (prompt/persona seed) so Extend/Critique receive their input.

## 3. Deliberation (one bounded critique round → Captain synthesis)
- [ ] 3.1 The protocol: members produce positions → **one structured critique round** → the **Captain** synthesizes (no new role; richer deliberation is a later evidence-driven extension). Always terminates and presents.
- [ ] 3.2 **Termination under failure**: a stalled/Dead member is excluded (Captain synthesizes from survivors); a cap-subset still converges; the Plan phase never hangs. Cassette tests assert **termination/exclusion/bounded-rounds/artifacts** (convergence *quality* is the gated real-CLI lane's job — stated, not implied).

## 4. Plan artifacts (one value) + involvement gate
- [ ] 4.1 **`plan.json` is THE versioned plan value; `plan.md` is its deterministic rendering**, both written at `{project}/.orc/goals/<goal_id>/` via a typed **`EngineCommand::PlanArtifact{goal, plan}`** edge effect (no file I/O in the fold; no "re-sync" — only `render(value)`); decision points included.
- [ ] 4.2 A direct `plan.md` edit reaches the fold as **`EngineEvent::PlanEdited{goal}`** (named edge producer) and is **input to re-deliberation**, never the plan itself.
- [ ] 4.3 **Involvement gates surfacing, not deliberation**: involve-on (or empty=always) → present + `EmitCondition(PLAN_REVIEW)` + await Approve; involve-off (YOLO) → synthesize and proceed to Decompose unsurfaced.

## 5. The co-planning loop + re-entry
- [ ] 5.1 Feedback (conversation or `PlanEdited`) **re-spins the same board** → a **new plan version**; the open `PLAN_REVIEW` is not resolved by feedback.
- [ ] 5.2 **Approve carries the plan version/hash** (approval of a value; a stale-version Approve is rejected) → decomposition driven by **exactly the approved `plan.json` version** (`CreateBead` with description/acceptance, `AddBeadDependency`) → Dispatch; Approve resolves `PLAN_REVIEW` via `PlanApproved`.
- [ ] 5.3 **Re-entrancy**: a re-fired plan-review gate or a mid-build `PLAN_INVALIDATED` (goal returns to Plan) re-enters the **same** board; the board emits `PLAN_INVALIDATED` (FYI; auto-resolves on `Replanned`).

## 6. Wire + validation
- [ ] 6.1 New wire variants (`LaunchSpec`, the plan value/version types, `PlanArtifact`/`PlanEdited`, the input mode) with companion `*Tag` + `ALL`; `ts-rs` regen; drift + round-trip + `never`-default gates green.
- [ ] 6.2 `openspec validate add-rewrite-phase-3b-co-planning-board --strict`; `cargo fmt --check` + `clippy -D warnings`; all lanes + gates green.
- [ ] 6.3 Add a numbered ADR for the board deliberation/state machine to the §17 register and link the deployed 3b spec.
