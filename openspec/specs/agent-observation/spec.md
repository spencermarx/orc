# agent-observation Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-1-supervision. Update Purpose after archive.
## Requirements
### Requirement: Typed agent-observation union
Agent observations SHALL be expressed as a single typed `AgentObservation` union that every adapter
yields, narrowed exhaustively (no catch-all). The supervisor SHALL consume this union uniformly
regardless of which harness produced it.

#### Scenario: Observation narrows exhaustively
- **WHEN** the supervisor processes an `AgentObservation`
- **THEN** it matches every variant with no catch-all arm, and adding a variant fails to compile until handled

### Requirement: Structured substrate, capture fallback
Where a harness emits structured signals (Claude: hooks + transcript JSONL), those SHALL be the
observation substrate. Where it does not, observation SHALL fall back to a durable `pipe-pane` log plus
normalized `capture_pane` content matched against ready/awaiting/hung signatures **recorded from the real
CLI**. Screen capture SHALL be the documented fallback, never the substrate where structured data exists,
and its signatures SHALL be derived from real recordings, never hand-authored.

#### Scenario: Claude observed from hooks/transcript
- **WHEN** a `claude` agent completes a turn
- **THEN** the supervisor derives the observation from its hooks/transcript, not from screen scraping

#### Scenario: Capture-only harness observed from normalized capture
- **WHEN** a capture-only harness changes state
- **THEN** the supervisor derives the observation from normalized capture + signatures

### Requirement: Durable transcript opened at pane birth
A durable `pipe-pane` log SHALL be opened at pane birth so an agent's output is never lost while the
daemon is down.

#### Scenario: Output during downtime is preserved
- **WHEN** an agent emits output while the daemon is not running
- **THEN** that output is present in the durable log and recoverable on reconnect

### Requirement: Churn does not flap liveness
Ticking counters, spinners, and status-line redraws SHALL NOT be read as activity or idle flapping;
observation SHALL normalize such regions before deciding a state changed.

#### Scenario: A spinning agent stays Working without churn
- **WHEN** an agent renders a ticking spinner/counter while doing nothing else
- **THEN** no spurious observation deltas are produced, and a genuinely idle agent is still detected

### Requirement: Signal precedence and hysteresis
Where a harness yields both a structured signal and a capture-derived signal, the structured signal SHALL
take precedence, and the arbitration SHALL be a total, exhaustively-matched function (no catch-all). A
liveness state transition SHALL require a configurable dwell/stability window (hysteresis) so a single
ambiguous frame cannot flap the agent between states.

#### Scenario: Structured signal overrides a stale capture frame
- **WHEN** the transcript/hook reports a turn complete while a capture frame still shows a spinner
- **THEN** the structured "turn done" wins and the agent is reported Idle, not Working

#### Scenario: A transient frame does not flap state
- **WHEN** a single ambiguous frame would suggest a state change but the dwell window has not elapsed
- **THEN** no liveness fact is emitted until the state is stable across the window

### Requirement: Lossless asynchronous event channel with backpressure
Agent output and pane-lifecycle events (output, pane death, activity) SHALL be consumed as a **lossless,
asynchronous** stream rather than by polling alone (the tmux control-mode `%output`/`%window-*`/pane-dead
notification channel is the means), with rendered `capture_pane` used for signature matching and the
durable `pipe-pane` log for gap recovery. The channel SHALL apply **flow control** (control-mode
pause / `refresh-client`) so a chatty agent fleet can neither overwhelm the daemon nor drop output.

#### Scenario: Output is consumed losslessly under load
- **WHEN** several agents emit output faster than it is processed
- **THEN** flow control throttles the sources and no agent output is lost or dropped

