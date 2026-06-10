## Context

Phase 3b — the co-planning Architecture Board, built as genuine multi-agent deliberation (review decision
(b), full scope). Scope: high-level plan §10 Phase 3 + §16; design spec §16 (co-planning + the board).
Split from the single Phase-3 change (decision (a)); depends on `add-rewrite-phase-3a-orchestration-core`
(the lifecycle fold's Plan phase invokes the board) and the Phase-1 supervisor launch path.

## Goals / Non-Goals

- **Goals:** a real multi-agent Architecture Board — roster members run as agent sub-sessions, deliberate
  to consensus, present a synthesized `plan.md`/`plan.json` + decision points; a user-shapable roster; the
  feedback→re-spin loop; Approve → internal bead decomposition.
- **Non-Goals:** rendering the co-planning surface (Phase 4–5); the rest of the lifecycle (3a); cost (3c).

## Decisions

- **Genuine multi-agent (decision b — full scope, no shortcut).** Each roster member is a real agent
  sub-session (`Launch{inhabits=goal}`, role `BoardMember`, with its discipline persona). The board
  **deliberates to consensus** and then presents — the user is shown the converged result, not a live
  debate to babysit.
- **A consensus/convergence protocol.** The board has an explicit, bounded deliberation that converges
  (members exchange/critique, a board orchestrator synthesizes), with a defined termination (consensus
  reached, or a bounded number of rounds then the orchestrator synthesizes the best result) — so
  deliberation always terminates and presents.
- **Roster as data, user-shapable.** The roster (default 5 + user-added/described) is data; the configured
  roster determines which member sub-sessions launch; a described role is fleshed out by the board.
- **Plan artifacts + the loop.** Output is the `plan.md` + `plan.json` companion pair + flagged decision
  points; feedback re-spins the **same** board (members re-deliberate with the feedback); Approve hands
  off to **internal** bead decomposition (the user never edits a bead graph).
- **Effects at the edges.** The board logic is part of the pure orchestration fold; launching member
  sub-sessions, capturing their output, and writing artifacts happen at the supervisor/store edges by
  executing the fold's emitted commands.

## Decisions (resolved with the user)

- **(b) Board deliberation model — RESOLVED (genuine multi-agent).** The board runs real per-role agent
  sub-sessions that converge to consensus; it is **not** a single planner presenting board-styled output.

## Risks / Trade-offs

- **Risk:** deliberation may not terminate / agents disagree forever. *Mitigation:* the bounded-rounds +
  orchestrator-synthesis termination rule guarantees a presented result.
- **Risk:** real-LLM nondeterminism makes board tests flaky. *Mitigation:* `fake-agent` cassettes drive
  deterministic per-member outputs through the real launch path; a gated real-CLI smoke stays non-blocking.
- **Risk:** N concurrent board members strain the fleet. *Mitigation:* board members count against the
  worker cap / Capacity like any agent (3a); the board roster size is bounded by config.

## Migration Plan

Direct cutover, additive on 3a + Phase 0/1/2. Any new wire variants via `ts-rs`; drift gates hold.

## Open Questions

- The exact consensus protocol (free deliberation vs structured critique rounds) and its termination
  bound — settle in the t-spec; the requirement fixes the *behavior* (converges, always presents).
