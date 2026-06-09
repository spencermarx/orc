# personas/

The **control plane**: markdown persona files, layered onto each agent CLI via that harness's
system-prompt mechanism. Personas describe agent roles and behavior boundaries; they are
human-editable and carry no runtime dependencies. The engine reifies only deterministic
orchestration as typed code — personas decide *meaning*, the engine decides *mechanics*.

Roles (populated as their phases land): Root-orc, Project-orc, Captain (goal orchestrator),
Engineer, Reviewer, Conflict-resolver, Scout, and the Architecture Board members. Project-level
overrides resolve ahead of these defaults and are **additive** — they layer on top of a project's
existing `CLAUDE.md`/`.claude/` configuration rather than replacing it.

Phase 0 ships no personas (no product features); this directory reserves the control plane.
