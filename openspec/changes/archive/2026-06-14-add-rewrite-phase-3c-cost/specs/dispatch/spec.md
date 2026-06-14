## ADDED Requirements

### Requirement: Dispatch consults the open budget escalation as a scope-level circuit-breaker
`ready()` SHALL consult an **open-condition query** — "an open `ESCALATION` with `cause=Budget` on this
project **or** its workspace" — as a **scope-level circuit-breaker** evaluated **before** the per-bead slot
loop: while one is open, dispatch emits no new launches for that scope and returns early (Capacity-style).
This **composes with, and does not replace,** the deployed **per-bead `GateKind::Dispatch` withhold** M2
wired into `ready()` (the two are orthogonal: the budget guard is a project/workspace circuit-breaker
released autonomously by cost re-evaluation; the dispatch gate is per-bead human approval released by
`Approve`). The deployed `gate.rs` doc comment ("3c consults this shape for budget") SHALL be corrected to
"3c consults the open-condition query for budget; it adds no `GateKind`". Already-running agents are
unaffected.

#### Scenario: An open budget escalation suspends new dispatch; the per-bead gate still works
- **WHEN** a project has an open `ESCALATION{cause: Budget}` and a `ready` bead
- **THEN** `ready()` returns early for that scope (no launch) — including after a daemon restart (the
  condition is hydrated with its cause before the boot `EvaluateReady`) — while the unrelated per-bead
  dispatch gate continues to gate other beads by human `Approve`
- **AND** when cost resolves the budget escalation (autonomous re-evaluation), the circuit-breaker lifts
  and dispatch resumes under the worker cap
