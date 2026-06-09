# workspace-foundation Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-0-foundation. Update Purpose after archive.
## Requirements
### Requirement: Canonical monorepo layout
The repository SHALL be organized into the canonical rewrite layout — `daemon/` (a Rust cargo workspace
with `supervisor/`, `engine/`, `store/`, `cost/`, `api/` members), `protocol/`, `app/`, `shell-native/`,
`personas/`, `harness/`, `e2e/`, and `docs/` — with a one-way internal dependency direction
(`supervisor → engine`, `api → store → engine`) and no other top-level product source trees.

#### Scenario: Layout present on a fresh checkout
- **WHEN** a contributor clones the repository
- **THEN** the `daemon/`, `protocol/`, `app/`, `shell-native/`, `personas/`, `harness/`, `e2e/`, and `docs/` trees exist
- **AND** no legacy `packages/cli`, `packages/commands`, `packages/personas`, or empty `packages/*` stub trees exist

### Requirement: Pinned, reproducible toolchains
The workspace SHALL pin the Rust toolchain (via `rust-toolchain.toml`) and the TypeScript toolchain (via a
pnpm workspace with a pinned Node/Bun version), and SHALL expose a single command per side to build, test,
and lint.

#### Scenario: Build and test from a clean environment
- **WHEN** `build` and `test` are run on a fresh checkout with the pinned toolchains installed
- **THEN** both the Rust daemon and the TypeScript app build and their test suites run with no missing-toolchain errors

### Requirement: Layered CI lanes
CI SHALL run the layered test lanes — unit, integration, contract, component, and end-to-end — as distinct
stages, with the contract and end-to-end lanes gating merges.

#### Scenario: CI exercises every lane
- **WHEN** a pull request is opened
- **THEN** CI runs the unit, integration, contract, component, and e2e lanes
- **AND** a failure in any gating lane blocks the merge

### Requirement: Specifications are the source of truth, with a supplementary ADR register
Architectural decisions SHALL be represented canonically in the OpenSpec specifications, which are the
single source of truth. A supplementary Architecture Decision Record register SHALL be maintained as
additional documentation in a new `./docs/adr/` directory, where each record (ADR-001 … ADR-014 from the
high-level plan) is a titled, status-bearing stub that links to the authoritative spec(s) encoding the
decision rather than restating them as a competing source.

#### Scenario: Decision is canonical in specs, referenced by the ADR
- **WHEN** a contributor inspects an architectural decision (e.g. backend = Rust, or CQRS-lite storage)
- **THEN** the decision is represented in the relevant OpenSpec capability spec as the source of truth
- **AND** the corresponding record under `./docs/adr/` links to that spec rather than duplicating it

