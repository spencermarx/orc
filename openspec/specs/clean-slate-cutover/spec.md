# clean-slate-cutover Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-0-foundation. Update Purpose after archive.
## Requirements
### Requirement: Removal of all v1 implementation artifacts
The change SHALL delete every v1 implementation artifact — the bash CLI (`packages/cli`), the command docs
(`packages/commands`), the v1 personas (`packages/personas`), the empty
`packages/{api,core,hub,ui,web,tui,desktop-mobile,shared-types}` stubs, the v1 `config.toml` /
`config.local.toml` schema, the v1 `docs/*`, and legacy command directories (e.g. `.windsurf`). No
deprecated code, directory, document, command, persona, or config file SHALL remain in the working tree.

#### Scenario: No v1 implementation survives
- **WHEN** Phase 0 is complete
- **THEN** none of the listed v1 paths exist in the working tree
- **AND** the old code is reachable only in git history

### Requirement: Rewritten top-level documentation
`README.md`, `CLAUDE.md`, and the `migrations/` content SHALL be rewritten to describe the new
architecture. No document SHALL be left stale behind an "outdated" banner.

#### Scenario: Docs describe the new system
- **WHEN** a reader opens `README.md` or `CLAUDE.md` after Phase 0
- **THEN** they describe the daemon + web-app architecture, with no references to the v1 bash CLI or TUI as the current system

### Requirement: Retirement of v1 specifications
The change SHALL retire the fourteen v1 capability specifications under `openspec/specs/` and the stale
`add-worktree-setup-hook` change, so that no specification describing the deleted v1 system survives.
Equivalent greenfield capabilities MUST be re-established in later phases as their implementation lands.

#### Scenario: v1 specs removed
- **WHEN** Phase 0 is complete
- **THEN** the v1 capability spec directories and the stale `add-worktree-setup-hook` change no longer exist under `openspec/`

### Requirement: no-v1-survivors CI gate
A CI gate SHALL fail the build if any retired v1 artifact survives — including any of the deleted v1 paths,
the bash CLI entry point, an empty `packages/*` stub, a surviving v1 spec directory, or any product
artifact whose name contains `v2`.

#### Scenario: Gate fails on a surviving v1 path
- **WHEN** a retired v1 path, a `packages/*` stub, a v1 spec directory, or a `v2`-named product artifact is present
- **THEN** the `no-v1-survivors` gate fails the build

#### Scenario: Gate passes on a clean tree
- **WHEN** no retired v1 artifact and no `v2`-named product artifact exist
- **THEN** the `no-v1-survivors` gate passes

### Requirement: Prior-rewrite branch removal
The parked `recovery/orcd-prior-rewrite` branch SHALL be deleted (on the user's confirmation) so that no
prior-rewrite artifact lingers as a reference.

#### Scenario: Prior-rewrite branch deleted
- **WHEN** the user confirms removal
- **THEN** the `recovery/orcd-prior-rewrite` branch no longer exists

