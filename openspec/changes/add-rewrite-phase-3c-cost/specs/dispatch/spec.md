## ADDED Requirements

### Requirement: Dispatch is suspended while a budget escalation is open
Dispatch SHALL consult the **open-condition query** — "an open `ESCALATION` with `cause=Budget` on the
project (or its workspace)" — and SHALL **not launch** new beads for a scope while one is open. This is how
"pause the fleet" is mechanized: **the open condition is the pause** (no separate budget-paused state to
set, clear, or lose on restart). Already-running agents are unaffected by dispatch; **resolving the
condition is the un-pause**, after which dispatch resumes the normal `ready` flow.

#### Scenario: An open budget escalation suspends new dispatch, across restarts
- **WHEN** a project has an open `ESCALATION{cause: Budget}` and a bead is `ready`
- **THEN** dispatch does not launch it — including after a daemon restart (the condition row persists)
- **AND** when the condition is resolved, dispatch resumes launching ready beads under the worker cap
