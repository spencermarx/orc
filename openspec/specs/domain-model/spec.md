# domain-model Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-0-foundation. Update Purpose after archive.
## Requirements
### Requirement: Single source-of-truth domain model
A single typed domain model SHALL define the core types of the system — the node/entity hierarchy
(Workspace → Project → Goal/Captain → Bead, plus ephemeral Scout / Board / Reviewer / Conflict-resolver
agents), run-states, domain statuses, the nine condition kinds with their payloads, the eight lifecycle
phases, and the command and event kinds — and SHALL be the sole source from which the wire-protocol types
are generated. No wire type SHALL be hand-authored independently of this model.

#### Scenario: Wire types are generated, not hand-written
- **WHEN** the wire types are regenerated from the domain model
- **THEN** the generated output matches the committed `protocol/` types exactly
- **AND** any hand edit to a generated wire type is detected by the drift gate and fails CI

### Requirement: Illegal states are unrepresentable
The domain model SHALL use discriminated unions with exhaustive matching (no catch-all default), and the
legal combinations of run-state and domain-status SHALL be enumerated such that an illegal combination is
either unrepresentable in the type system or rejected by a validating constructor.

#### Scenario: Illegal run-state/status combination rejected
- **WHEN** code attempts to construct an entity in an illegal run-state × domain-status combination
- **THEN** the attempt is a compile error or is rejected by the validating constructor at the boundary

#### Scenario: Exhaustive matching enforced
- **WHEN** a new variant is added to a domain union
- **THEN** every exhaustive `match` over that union fails to compile until the new variant is handled

### Requirement: Data-driven conditions and phases
The nine conditions SHALL be expressed as data-driven descriptors carrying their metadata (needs-you flag,
auto-resolve trigger, KIND label, routing), and the eight lifecycle phases SHALL be a configurable data
structure — so that adding or adjusting a condition or phase is a data change, not edits scattered across
emitter, projection, and UI code.

#### Scenario: Adding a condition is data-only
- **WHEN** a new condition descriptor is added to the model
- **THEN** routing, the needs-you rollup, and the KIND label derive from the descriptor without bespoke per-condition branching

### Requirement: Parametric supervised-worker protocol
The supervision protocol between an engineer and its captain SHALL be the same parametric definition as the
protocol between a captain and its project, modeled once and instantiated per tier.

#### Scenario: One protocol, two tiers
- **WHEN** the supervised-worker protocol changes
- **THEN** the change applies to both the engineer↔captain and captain↔project tiers from a single definition

