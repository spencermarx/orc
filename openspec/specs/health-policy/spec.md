# health-policy Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-1-supervision. Update Purpose after archive.
## Requirements
### Requirement: Supervisor emits raw liveness facts only
The supervisor SHALL emit a typed `LivenessFact` union (output delta, awaiting-input, turn-done, pane-dead
with exit status, heartbeat) and SHALL NEVER decide or name a domain-health state. Naming health is the
engine's responsibility alone.

#### Scenario: Supervisor never names health
- **WHEN** an agent stops emitting output past the stall threshold
- **THEN** the supervisor emits the underlying liveness facts (e.g. no output delta + heartbeat) and does
  not itself mark the agent "Stalled"

#### Scenario: No engine input carries a domain health state
- **WHEN** the engine fold's input variants are enumerated
- **THEN** every supervisor input is a `LivenessFact`, and there is no input variant carrying a domain
  `RunState` (the Phase-0 `RunStateObserved` input is removed; `RunState` is the engine's *output* only)

### Requirement: Engine HealthPolicy folds facts and timeouts
The engine SHALL fold `LivenessFact`s plus per-project timeouts and an injected clock into domain health
transitions, as part of the pure fold with **zero I/O**. The progression SHALL be: Working/Idle/Awaiting →
**Stalled** (stall timeout elapsed without progress) → **respawn** (restart timeout) → **Dead** (bounded
respawns exhausted). Timeouts SHALL be exercised under virtualized time.

#### Scenario: Stall then restart then dead, under virtual time
- **WHEN** an agent produces no progress and virtual time advances past the stall, then restart, then
  bounded-respawn limits
- **THEN** the engine transitions it Stalled → respawn → Dead, emitting the corresponding effects, with no
  real-clock waiting

### Requirement: Auto-respawn in the existing worktree; Dead is never auto-torn-down
On the restart timeout a Stalled agent SHALL be auto-respawned **in its existing worktree**, with the
respawn surfaced in the stream. A Dead agent SHALL be escalated and SHALL NEVER be auto-torn-down (its
worktree may hold uncommitted work).

#### Scenario: Respawn reuses the worktree; death preserves it
- **WHEN** a Stalled agent hits the restart timeout
- **THEN** it is respawned in the same worktree and the respawn is visible in the stream
- **AND** when respawns are exhausted the agent is marked Dead and escalated, with its worktree left intact

### Requirement: Capacity is a throttle, not a failure
Dispatching beyond the per-project worker cap SHALL yield a Capacity signal (informational throttle), not
an error or a failed run.

#### Scenario: Over-cap dispatch throttles
- **WHEN** dispatch would exceed the configured worker cap
- **THEN** a Capacity signal is produced and no run is failed

### Requirement: Zero-problematic-state guarantee
No supervised session SHALL ever be silently hung, zombie, stalled, orphaned, or left with an unanswered
prompt. Every such state SHALL have a defined detection and a defined exit (resolve, respawn, reap, or
escalate), and this SHALL be proven by tests that deterministically induce each state in real tmux.

#### Scenario: Every problematic state is detected and resolved or escalated
- **WHEN** `fake-agent` induces a hung, zombie, stalled, orphaned, or unanswered session in real tmux
- **THEN** the system detects it and drives it to a defined exit, leaving no session in an unknown state

