# walking-skeleton Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-0-foundation. Update Purpose after archive.
## Requirements
### Requirement: End-to-end vertical slice
The system SHALL provide a runnable vertical slice that threads every architectural layer and is covered by
an end-to-end test: the daemon boots, the WebSocket server comes up, the UI connects, an idempotent command
round-trips, and a `fake-agent` launches in a tmux pane and streams its output through the daemon to the
UI. This slice carries no product surface beyond a single streamed pane.

#### Scenario: Walking-skeleton e2e passes
- **WHEN** the end-to-end walking-skeleton test runs against the localhost web build, the real daemon, and a `fake-agent`
- **THEN** the daemon boots, the UI connects over WebSocket, a command round-trips, and the `fake-agent`'s streamed output appears in the UI

### Requirement: Daemon boot and reconcile
On start the daemon SHALL run a boot sequence — migrate, reconcile against the live tmux fleet, then resume
— and SHALL survive a restart without losing or duplicating known agents, rebuilding their identity from
durable pane metadata rather than from process state held in memory.

#### Scenario: Restart re-discovers running agents
- **WHEN** the daemon is restarted while a `fake-agent` pane is alive
- **THEN** after boot the daemon re-discovers that pane from its durable metadata and reports it exactly once, with no duplicate and no loss

