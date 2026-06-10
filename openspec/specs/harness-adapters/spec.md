# harness-adapters Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-1-supervision. Update Purpose after archive.
## Requirements
### Requirement: Orchestration-shaped adapter trait
A single adapter trait SHALL define each harness by the operations orchestration needs — spawn argv,
ready/awaiting/done signatures, permission grammar, observation source, and cost telemetry — and SHALL NOT
be shaped to any one harness's surface. Adding a harness SHALL require only a new adapter, with no change
to its callers.

#### Scenario: A new harness needs only an adapter
- **WHEN** a new harness adapter implementing the trait is registered
- **THEN** the supervisor drives it through the trait with no caller changes

### Requirement: Behavioral contract suite
Every harness adapter SHALL pass one shared behavioral-contract suite exercised against `fake-agent`
(replaying that harness's real recordings), covering launch, observation, prompt delivery, permission
answering, and lifecycle transitions. The suite SHALL assert observable behavior, not implementation.

#### Scenario: Each adapter passes the same contract
- **WHEN** the contract suite runs for an adapter
- **THEN** that adapter satisfies every checklist item against `fake-agent`, indistinguishable at the pane
  boundary from a real CLI

### Requirement: Per-harness fidelity matrix
The system SHALL publish a per-harness fidelity matrix recording which signals each harness provides
(structured hooks/transcript vs capture-only), and the health model SHALL degrade honestly where a
harness's signals are weaker — never claiming a fidelity a harness does not have.

#### Scenario: Capture-only harness reflected honestly
- **WHEN** the matrix is consulted for a harness without structured signals
- **THEN** it shows capture-based detection, and that harness's observations are sourced from normalized
  capture rather than hooks/transcript

### Requirement: Uniform real fidelity bar — recorded from real, verified against real
Every harness in the supported set SHALL be held to one bar: its ready/awaiting/hung signatures and
permission grammar SHALL be **recorded from the real CLI** (cassettes), `fake-agent` SHALL replay those
recordings for deterministic CI, and a **gated, periodic real-CLI verification suite** SHALL run the same
behaviors against the actual CLI so the adapter and `fake-agent` cannot drift from reality. No harness
SHALL be supported via hand-authored detection. A harness whose CLI is not available to record and verify
SHALL be marked **not yet supported** (added later to the same bar), never stubbed.

#### Scenario: A supported harness is recorded and verified, not faked
- **WHEN** a harness is in the supported set
- **THEN** its signatures and permission grammar come from real-CLI recordings, `fake-agent` replays
  them, and the gated real-CLI suite verifies the adapter against the actual CLI

#### Scenario: An unavailable harness is honestly excluded, not stubbed
- **WHEN** a harness's CLI cannot be installed/authenticated to record and verify
- **THEN** it is marked not-yet-supported in the fidelity matrix, rather than supported via hand-authored
  detection

### Requirement: Phase-1 supported set
The Phase-1 supported set SHALL be all four known harnesses — `claude`, `codex`, `gemini`, and `opencode`
— plus the `fake` replay binary. Each SHALL meet the uniform real fidelity bar (recorded-from-real
signatures + permission grammar, replayed by `fake-agent`, verified by the gated real-CLI suite).

#### Scenario: All four harnesses recorded and verified
- **WHEN** Phase 1 is complete
- **THEN** claude, codex, gemini, and opencode each have real-CLI recordings, a passing behavioral-contract
  suite, and a gated real-CLI verification, and the fidelity matrix lists each with its signal source

