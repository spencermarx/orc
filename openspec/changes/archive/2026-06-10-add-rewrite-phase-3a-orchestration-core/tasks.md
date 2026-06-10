# Tasks — Phase 3a: Orchestration core

> Additive on deployed Phase 0/1/2. §1 extends the pure engine fold with orchestration state + `WorkerSignal`
> ingestion (everything builds on it); §2–§7 are the orchestration policies (each a fold emitting Phase-2
> commands); §8 the control plane; §9 wire + validation. The engine stays a **pure fold, zero I/O** — all
> effects run at the edges. Real collaborators + `fake-agent` + virtualized `Clock`; **no sleeps**; zero
> retries on L1–L3. The co-planning board (3b) and cost (3c) are sibling changes; this is the foundation.

## 1. Orchestration fold foundation
- [x] 1.1 Extend the engine fold with **orchestration state** (per-goal lifecycle + per-bead review aggregates) alongside `FleetState`; pure fold, zero I/O.
- [x] 1.2 **`WorkerSignal` ingestion**: a typed event carries `WorkerSignal{Working|NeedsReview|Question|Blocked|Completed}` (from the supervisor's structured observation) into the fold; define the fold for **all five** variants (progress / review-entry / QUESTION / BLOCKED / merge-policy). **Carrier RESOLVED (arch board, design.md decision (d)):** its own first-class fold input `EngineEvent::Worker{run, signal, now_ms}` (sibling of `Liveness`, clock-as-data), **not** the observation channel; record only the folded **consequences** (existing `EventKind`s), **never** a raw `WorkerSignalled` wire echo.
- [x] 1.3 **Both supervision tiers**: instantiate the deployed parametric protocol at `EngineerUnderCaptain` **and** `CaptainUnderProject` from the single definition (no per-tier branching); a captain is launched (`Launch{inhabits=goal}`) and its signals fold identically.
- [x] 1.4 The fold emits the deployed Phase-2 commands (+ `SendPrompt` for down-channel) + git-topology ops; the shell executes them. Table-driven fold tests.
- [x] 1.5 Ingest a `BudgetExceeded` fact (from cost, 3c) → pause + escalate through the **single** safety-net chokepoint (the seam to 3c).

## 2. Configurable phases-as-data lifecycle
- [x] 2.1 Model the phase rail as **data**, and **each phase carries (as data) its emitted-command set + policy condition** — the engine folds over it with **no per-phase branching**; the default investigate→…→deliver rail is one composition.
- [x] 2.2 Each phase drives its commands + emits its condition generically (review→GOAL_REVIEW, deliver→DELIVERY; PLAN_REVIEW is the board's, 3b); the Investigate phase launches Scouts and Setup routes the worktree hook, both from phase data.
- [x] 2.3 Prove a **custom rail** (omits/reorders known phases) is driven with no engine code change.
- [x] 2.4 **Discovery**: extend `WorkerSignal` with `Found{kind: OutOfScope|PlanIssue, detail}` (companion `*Tag`+`ALL`); out-of-scope → `CreateBead` + escalate; plan-issue → `EmitCondition(PLAN_INVALIDATED)` + re-enter Plan.

## 3. Dispatch
- [x] 3.1 Assign Phase-2 **`ready`** beads via `Launch{inhabits=bead}` + `AssignBead`, respecting the worker cap (→ Capacity); the **assignment brief composes** the bead's fields (desc + acceptance + plan context) with the routed assignment-brief NL hook.
- [x] 3.2 **Wave dispatch**: on a bead becoming `Done`, re-evaluate `ready` and dispatch newly-ready dependents (subject to the cap).

## 4. Review loop
- [x] 4.1 **Dev review** (always-on) + **goal review** (opt-in; empty hook = skip) via the deployed protocol; the **orchestrator** judges (not the reviewer).
- [x] 4.2 The round counter on the Phase-2 `bead_review` column bounds rounds: `ApproveReview` → ff-merge + `SetBeadStatus(Done)`; `RequestChanges` → `Reviewing{round+1}`; **max → `EmitCondition(ESCALATION)`** (single-emit via the authoritative column + deployed condition idempotency). Virtualized-time tests.
- [x] 4.3 **Down-channel delivery + reset**: `RequestChanges{feedback}` → deliver via `SendPrompt` + reset bead to `Building`; `ProvideAnswer{answer}` → deliver + `ResolveCondition` + resume.
- [x] 4.4 **Goal-review gate**: all beads `Done` → (if `[review.goal]` set) goal review; fail → `CreateBead` corrective + re-Dispatch + re-review; max goal-rounds → `ESCALATION`; pass/skip → advance to Deliver (delivery never precedes a goal-review pass).

## 5. Approval + autonomy + the hard safety net
- [x] 5.1 The binary **gates** (Approve dispatch, Approve merge: ask/auto) consulting the per-project **posture** (YOLO→harness auto-accept / Interactive ask).
- [x] 5.2 The **per-goal involve-me NL gates** (plan, delivery): involvement requested (or empty="always") → pause + `EmitCondition(PLAN_REVIEW/DELIVERY)`; explicit opt-out → proceed.
- [x] 5.3 The **non-bypassable safety net**: blocked / max-rounds / unsettled conflict / out-of-scope / question / **Dead** always escalate, even under YOLO — one engine chokepoint with an **exhaustive table-driven (posture × signal)** test; budget escalation enters via the same chokepoint (§1.5).
- [x] 5.4 **Halt** honored (reap, **worktree preserved**); **Dead** (respawns exhausted) → `ESCALATION`, never auto-torn-down.

## 6. Conflict-resolver + rebase
- [x] 6.1 On a Phase-2 ff-merge **conflict**, spawn the conflict-resolver agent (`Launch{inhabits}`); escalate **only if** unsettled.
- [x] 6.2 **Rebase-on-divergence**: a non-fast-forward divergence with no true conflict → invoke the deployed rebase primitive then ff-merge; only a true conflict spawns the resolver.

## 7. Delivery
- [x] 7.1 **Configured pipeline** vs default **manual branch-presentation** (empty → present the goal branch); **never merge to main** unasked.
- [x] 7.2 A fully-delivered goal → `EmitCondition(GOAL_COMPLETE)` (FYI/ack), distinct from `DELIVERY`.

## 8. Control plane (personas + NL-hooks)
- [x] 8.1 **Personas** as markdown via the system-prompt, resolved `{project}/.orc/{role}.md` > default `personas/{role}.md`, **additive** (layered on the harness config); create the default-role persona texts under `personas/`.
- [x] 8.2 **Config NL-hook routing**: route each hook (branching/worktree/dispatch/review/delivery/involve-me) to the right agent at the right moment and **never parse** it.

## 9. Wire + validation
- [x] 9.1 New wire surface (carrier RESOLVED — decision (d): the ingestion event is the engine-internal `EngineEvent::Worker`, **not** a recorded wire `EventKind`): add `WorkerSignal::Found{kind, detail}` with a companion `WorkerSignalTag` + `tag()` + `ALL`; add the `BudgetExceeded` fold input (`EngineEvent::BudgetExceeded`, the 3c seam). Regenerate `ts-rs`; drift + round-trip + `never`-default gates green.
- [x] 9.2 `openspec validate add-rewrite-phase-3a-orchestration-core --strict`; `cargo fmt --check` + `clippy -D warnings`; all Rust + TS lanes + wire-drift + `no-v1-survivors` gates green.
- [x] 9.3 Update the ADRs touched (ADR-004 parametric protocol — both tiers; ADR-005 phases-as-data) → link the now-deployed 3a specs.
