# agent-supervision Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-1-supervision. Update Purpose after archive.
## Requirements
### Requirement: Interactive per-harness launch
Agents SHALL be launched as long-lived **interactive** sessions in a tmux pane — never via `claude -p`,
`--print`, or any headless one-shot mode. The launch SHALL run in the agent's git worktree (as cwd),
deliver the persona via the harness's system-prompt mechanism, and mint a session id where the harness
supports one. The real CLI and `fake-agent` SHALL use the one shared launch path.

#### Scenario: Claude launched interactively, never headless
- **WHEN** an engineer agent is launched on the `claude` harness
- **THEN** `claude` runs interactively in a pane whose cwd is the bead worktree, with the persona supplied
  as a system prompt and a minted `--session-id`
- **AND** the spawn argv contains no `-p`/`--print`/headless flag

#### Scenario: Every supported harness launches interactively from its adapter
- **WHEN** an agent is launched on any supported harness (claude, codex, gemini, opencode)
- **THEN** its spawn argv comes from that harness's adapter, runs interactively with no `-p`/headless
  flag, carries the persona as a system prompt, and mints a session id only where the harness supports
  one (recorded in the fidelity matrix)

### Requirement: Extended AgentHost port
The `AgentHost` port SHALL expose the full supervision contract — launch a typed `AgentLaunch`, observe,
send a prompt, answer a prompt, respawn, reap, and reconcile — so the `api` crate drives supervision only
through the port and remains free of tmux/git/process dependencies.

#### Scenario: api drives supervision only through the port
- **WHEN** the api handles a supervision command
- **THEN** it invokes the corresponding `AgentHost` method
- **AND** the `api` crate has no direct tmux, git, or process dependency

### Requirement: Typed pane lifecycle with a watchdog
Each agent pane SHALL progress through one typed lifecycle — spawn → live → idle/awaiting → stalled →
respawn → dead → reaped — and SHALL carry a per-pane watchdog/heartbeat derived from output activity, so a
pane is never in an unknown or untracked state.

#### Scenario: Heartbeat tracks activity
- **WHEN** a pane produces output
- **THEN** its heartbeat advances and its lifecycle reflects a live/working state
- **AND** when output ceases past the stall threshold the watchdog surfaces it as a liveness fact (the
  health decision is the engine's, per the health-policy capability)

#### Scenario: A crashed agent is observable as dead, never live
- **WHEN** an agent process crashes
- **THEN** `remain-on-exit` keeps its pane (flagged `pane_dead`), the supervisor emits a `PaneDead{status}`
  liveness fact, and the agent is never reported live

### Requirement: Orphan and zombie reaping
No agent pane or child process SHALL survive a teardown, and any orphan left by a prior run SHALL be
detected and reconciled. There SHALL be no leaked panes or processes.

#### Scenario: Teardown leaves nothing behind
- **WHEN** an agent run is torn down
- **THEN** its pane and child process are gone and no orphan remains

#### Scenario: Prior-run orphan reconciled
- **WHEN** the supervisor encounters a pane carrying `@orc_*` identity for a run it does not own
- **THEN** that orphan is reconciled (adopted or reaped), never silently ignored

