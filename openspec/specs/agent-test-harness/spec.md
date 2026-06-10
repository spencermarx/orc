# agent-test-harness Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-0-foundation. Update Purpose after archive.
## Requirements
### Requirement: Deterministic fake-agent CLI
The harness SHALL provide a deterministic TTY binary (`fake-agent`), launched through the same adapter
path a real harness uses, that renders an alternate-screen TUI, supports bracketed paste (and a mode with
bracketed paste **disabled**), displays ticking counters/spinners, raises permission and question prompts,
and can go idle, hang, crash, or ring the terminal bell on cue from a **script**. It SHALL additionally
**replay cassettes recorded from a real CLI** (`.cast` transcripts + per-harness permission grammars +
ready/awaiting/hung frames): the script controls *state and failure modes*, while the cassette supplies
*real-derived output fidelity* — so the binary is never a hand-authored guess of a harness's behavior. A
Claude-equivalent profile SHALL emit hooks and a transcript JSONL file. The daemon's transport tests
SHALL NOT be able to distinguish it from a real CLI at the transport boundary.

#### Scenario: Scripted behaviors reproduce deterministically
- **WHEN** `fake-agent` is driven by a script specifying a sequence of outputs, a permission prompt, then idle
- **THEN** it renders those outputs, presents the prompt, and enters idle, reproducibly on every run

#### Scenario: Cassette replay reproduces real-CLI output
- **WHEN** `fake-agent` replays a cassette recorded from a real harness
- **THEN** it renders that harness's real observable behavior (frames, prompt grammar) deterministically,
  indistinguishable at the transport boundary from the real CLI

### Requirement: Real-collaborator integration fixtures
Integration tests SHALL run against real collaborators — real tmux on a private socket, real git in
throwaway temporary repositories, and real SQLite in temporary databases — mocking only true external
services not under the project's control.

#### Scenario: Integration test drives real tmux, git, and SQLite
- **WHEN** an integration test runs
- **THEN** it operates a real tmux server, a real git repository, and a real SQLite database, with no in-process fakes substituting for them

### Requirement: Engine pure-fold test scaffold
The engine SHALL be testable as a pure fold of `(state, event) → (state', commands)` with zero I/O, and the
harness SHALL provide a table-driven scaffold for exercising it without tmux, SQLite, or the network.

#### Scenario: Engine tested without I/O
- **WHEN** an engine test runs a sequence of events through the fold
- **THEN** it asserts the resulting state and emitted commands without touching tmux, SQLite, or any socket

### Requirement: Deterministic timing
Tests SHALL use virtualized time and wait-until conditions rather than sleeps, and the unit, integration,
and contract lanes SHALL run with zero retries.

#### Scenario: Time-based behavior tested without real waiting
- **WHEN** a test exercises a timeout-driven transition (e.g. a stall threshold)
- **THEN** it advances virtualized time to trigger the transition without any real-clock delay

### Requirement: Problematic-state failure coverage
The harness SHALL be able to induce — and tests SHALL assert detection of — every problematic session
state: hung, zombie, stalled, orphaned, and unanswered.

#### Scenario: Each failure mode is induced and detected
- **WHEN** the harness induces a hung, zombie, stalled, orphaned, or unanswered session
- **THEN** the corresponding detection test observes that exact state and no session is silently left in an unknown state

