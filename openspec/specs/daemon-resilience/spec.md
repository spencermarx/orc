# daemon-resilience Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-1-supervision. Update Purpose after archive.
## Requirements
### Requirement: Boot sequence rebuilds liveness from durable signals
On start the daemon SHALL extend the walking-skeleton boot reconcile (migrate → reconcile against the live
tmux fleet → resume, which rediscovers identity from pane `@orc_*` metadata) by additionally rebuilding
each agent's **liveness** from durable signals (the `pipe-pane` log + pane death/metadata). It SHALL NOT
infer liveness from a single fresh capture.

#### Scenario: Boot rebuilds liveness from durable state
- **WHEN** the daemon starts with agents already running in the tmux server
- **THEN** after the walking-skeleton identity reconcile, it rebuilds each agent's liveness from its
  durable log, not from one momentary capture

### Requirement: Observation resumes after restart without loss or duplication
Building on the walking-skeleton's identity re-discovery, a daemon restart SHALL resume **observation** of
every re-discovered agent exactly once, rebuilding each agent's liveness from its durable signals with no
lost or duplicated liveness state.

#### Scenario: Observation resumes for each agent once
- **WHEN** the daemon is restarted while multiple agents are alive
- **THEN** each agent's observation resumes exactly once from its durable signals, with no duplicate and
  no loss

### Requirement: Per-agent fault isolation
A wedged, hung, or misbehaving pane SHALL NOT stall the daemon or block observation/supervision of other
agents.

#### Scenario: One hung agent does not block the fleet
- **WHEN** one agent's pane hangs
- **THEN** the daemon and every other agent continue to be observed and driven normally

### Requirement: Transcript-gap recovery
Output produced while the daemon was down SHALL be recovered from the durable log on reconnect, so the
observed transcript has no gap across a daemon restart.

#### Scenario: Downtime output is recovered
- **WHEN** an agent emits output during a daemon outage and the daemon then restarts
- **THEN** the recovered transcript includes that output with no gap

