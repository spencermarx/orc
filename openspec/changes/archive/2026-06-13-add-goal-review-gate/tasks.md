# Tasks — The goal-review gate + durable gates-as-data (M2)

> Re-grounded post-M1: the config field/override/hooks are DEPLOYED (consume, don't add); this change owns
> the fold semantics + the **durable gate record** continuity rebuilds from + the dead goal-tier verdict
> path. Real-collaborator tests, virtualized time, no sleeps; direct cutover (the booleans and the dead
> standing arm are deleted here).

## 1. The GOAL_REVIEW involve gate
- [x] 1.1 Add **`InvolveMoment::GoalReview`** + set the Review `PhaseAction.involve`; resolution via the deployed `involve_gate(g.involve.goal_review, &config.involve_in_goal_review)` (override beats default; polarity as deployed).
- [x] 1.2 **Delete the dead standing-condition arm** (the involve arm replaces the unconditional Review-entry emit; no second emit mechanism).
- [x] 1.3 **Compose** Deliver: when involved, wait for `GoalReviewApproved`; both the human approval and the reviewer-verdict path clear before Deliver; `never` → the verdict advances as today. One emit, no double-advance.

## 2. Gates-as-data, durable (the record continuity consumes)
- [x] 2.1 Replace the **two** gate booleans (`awaiting_merge_approval`, `delivery_pending` — the complete inventory) with one **`withheld (GateKind, EntityRef)`** collection; `GateKind = Dispatch | Merge | GoalReview | Delivery`; **at most one withheld gate per entity** (enforced invariant).
- [x] 2.2 **Persist it through the seam**: `WithholdGate`/`ReleaseGate` entity-commands + paired activity events + the authoritative record (a versioned-step migration); companion `*Tag`+`ALL`; `ts-rs` regen + drift/round-trip gates. A withheld gate survives restart.
- [x] 2.3 **Wire the dispatch gate**: `ready()` consults `gates.dispatch` via the same `withheld` discipline before launching (closing the deployed Approve-dispatch requirement).
- [x] 2.4 The **generic release**: `EngineEvent::Approve{on}` releases the matching withheld gate AND resolves the paired open condition via its descriptor's `AutoResolveTrigger` (fixes the open-`DELIVERY` leak; covers `GOAL_REVIEW`/`GoalReviewApproved`). Fix the stale `EngineEvent::Approve` doc comment.
- [x] 2.5 One exhaustive **`involve_gate(moment)`** accessor (delete the per-moment match arms).

## 3. The durable goal round + the live goal-tier verdict
- [x] 3.1 The **authoritative goal-review round** record, incremented on the **non-Review → Review `GoalPhaseSet` transition** (mirror of the bead rule); `max_goal_rounds` comparison re-based; the fold reads the record (the in-memory counter is deleted).
- [x] 3.2 **Bind the goal-tier verdict**: `apply_spawn` binds `(Reviewer, EntityRef::Goal)` → the goal's authoritative round; extend the producer's staleness check to goals — the goal reviewer's verdict folds live (today it is warn-dropped on a NULL bound round).

## 4. The goal-review hooks
- [x] 4.1 Launch the Review-entry reviewer with the routed **`config.goal_review`** + **`goal_review_judgment`** as its kickoff (never `kickoff: None` — a real reviewer parks); route **`goal_review_feedback`** into the corrective-bead brief. Verbatim, never parsed.

## 5. Validation
- [x] 5.1 Table-driven fold tests: involve-pause → one GOAL_REVIEW + Deliver blocked until approved; `never` → verdict advances; per-goal override beats default; generic release for every GateKind incl. paired-condition resolve; dispatch gate withholds/releases; at-most-one-gate invariant.
- [x] 5.2 Live tests: a withheld merge gate **survives a daemon restart** and releases; a goal-tier review round closes live (verdict not dropped) and its round survives restart; the goal reviewer receives its kickoff.
- [x] 5.3 `openspec validate add-goal-review-gate --strict`; `cargo fmt --check` + `clippy -D warnings`; all lanes + wire gates green; `migrations/CHANGELOG.md` entry.
