## ADDED Requirements

### Requirement: The command union is split by family
The wire command union SHALL be split by family — `CommandKind = Entity(EntityCommand) |
AgentControl(AgentCommand)` under one wire wrapper (each with companion `*Tag` + `ALL`) — so that routing a
command to the wrong seam is **unrepresentable**: `apply_domain` matches the family exhaustively
(entity-lifecycle → the transactional store seam; agent-control → the supervisor), and a misrouting is a
compile error, not a swallowed runtime rejection. (The deployed single-enum shape is what allowed the FATAL
silent drop.)

#### Scenario: Misrouting is a compile error
- **WHEN** a new agent-control command variant is added
- **THEN** the exhaustive family match forces it through the supervisor route; routing it to the store seam
  is not expressible

### Requirement: Fold-emitted agent-control commands ARE the client path
A fold-emitted `Launch{inhabits}` SHALL execute through **the same single launch function the client path
uses** (one function, two callers — no mirrored second implementation to drift): fold `AgentSpawned` into
fleet health (computing `over_cap` → `Capacity`), spawn via `host.launch`, persist the run→entity binding
(`apply_spawn(over_cap)`), and start `supervise_pane` — so a fold-launched run is stall/Dead-detected (the
zero-problematic-state invariant), never an unsupervised orphan. A fold-emitted `SendPrompt` SHALL resolve
the run's pane and deliver the text. (`AnswerPrompt`/`Halt` are client-only today.)

#### Scenario: A fold-dispatched bead launches a fully-supervised engineer via the one path
- **WHEN** the fold emits `AgentControl(Launch{inhabits=bead, …})` for a ready bead
- **THEN** the single launch path runs (health-fold + spawn + binding + supervision) — identical to a
  client-sent launch — and a fold-emitted `SendPrompt` is delivered to the run's pane

### Requirement: The human's commands have live producers
The human actions SHALL have wire producers into the fold: an **`Approve{on}`** command (releasing a
withheld gate — dispatch/merge/plan/goal-review/delivery) SHALL produce `EngineEvent::Approve`, and a
**`ProvideAnswer`/resume** command SHALL produce `EngineEvent::Resume` (delivering the answer to the run,
resolving the open QUESTION/BLOCKED, and resuming the worker). Without these, an Interactive-posture goal
parks at its gates with no wire path to release them — the "unanswered gate" failure this corpus exists to
kill, one layer up.

#### Scenario: An Interactive gate is releasable over the wire
- **WHEN** an approved bead awaits the merge gate under an Interactive project and the human sends `Approve{on}`
- **THEN** `EngineEvent::Approve` folds, the gate releases, and the merge proceeds
- **AND** a human answer to an open QUESTION produces `EngineEvent::Resume` — the answer is delivered and the worker resumes

### Requirement: The launch carrier is persona- and knob-typed
The launch carrier SHALL take a typed **`PersonaRef::Role(AgentRole) | Named(String)`** selector — the
default resolves by role (`{project}/.orc/{role}.md` > `personas/{role}.md`, additive, per the deployed
control-plane requirement); `Named` selects a specific persona (3b's per-member disciplines land purely
additively on this stable seam). The carrier SHALL also accept the **launch knobs** (yolo/agent flags,
template), seeded by config-resolution.

#### Scenario: Persona selection is typed at launch
- **WHEN** an engineer is launched (default selector) and later a board member is launched with `Named("security")`
- **THEN** the engineer gets its role-resolved persona and the board member its named discipline persona,
  through the same typed selector — no rework of the launch seam
