# control-plane Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-3a-orchestration-core. Update Purpose after archive.
## Requirements
### Requirement: Personas are markdown layered onto agent launches
Agent behavior SHALL be supplied as **markdown personas** layered onto each agent launch via the harness's
system-prompt mechanism. Persona resolution SHALL follow the order **`{project}/.orc/{role}.md` > the
default `personas/{role}.md`**, and personas SHALL be **additive** (they layer on top of the harness's own
config — CLAUDE.md/.claude — never replacing it). Personas are the control plane — not application code.

#### Scenario: A launched agent carries its resolved, additive persona
- **WHEN** an engineer is launched for a bead in a project with a `{project}/.orc/engineer.md` override
- **THEN** the project override is used (else the default `personas/engineer.md`), supplied as a system
  prompt that layers on top of the harness's existing config, not replacing it

### Requirement: Config NL-hooks are routed, never parsed
The engine SHALL **route** each config natural-language hook (branching, worktree setup, planning, bead
creation, dispatch brief, dev/goal review, delivery, involve-me) to the right agent at the right lifecycle
moment, and SHALL **never parse or interpret** the hook's semantics — the agent interprets it.

#### Scenario: A hook reaches the agent verbatim
- **WHEN** the worktree-setup hook fires for a new bead worktree
- **THEN** its natural-language string is delivered to the agent unparsed (the engine only chose the moment and the recipient)

