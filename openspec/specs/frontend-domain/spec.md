# frontend-domain Specification

## Purpose
TBD - created by archiving change add-frontend-domain-and-gateway. Update Purpose after archive.
## Requirements
### Requirement: The Domain layer is pure-TS total functions over the closed wire enums
The Domain layer (`app/src/domain/**`) SHALL be React-free, gateway-free, and `@tanstack`-free (dep-cruiser-
enforced from change 1), importing the `@orc/protocol` wire **types** directly (no parallel DTO hierarchy).
Every mapping over a wire enum SHALL be exhaustive so **adding a wire enum variant is a compile error in
Domain** — the frontend analogue of the backend's exhaustive match. For a **bare string-union** enum the
mechanism is **`satisfies Record<Enum, _>`**; for a **discriminated-union** input (e.g. `CommandOutcome`,
`DomainStatus`) it is an **exhaustive `switch` over the discriminant with a `never` default**; for a
**nullable** input (e.g. `ConditionCause | null`) the `null` case is handled explicitly. (Do not key a
`Record` by an object-typed union.) This covers at least:
`statusToChip(DomainStatus)` (round-bearing — renders "REVIEWING · R2" from `Reviewing{round}`),
`runStateToTreatment(RunState)`, `inboxSeverity(ConditionKind, ConditionCause|null)`, `needsYouCount`, the
cost-honesty mapping (`CostFigure` → label; `Unavailable` → "no telemetry · ‹harness›", never $0), and
`commandOutcomeTreatment(CommandOutcome)` (`Rejected{reason}` → inline error; `Applied`/`Duplicate` silent).

#### Scenario: A new wire enum variant fails to compile in Domain
- **WHEN** a variant is added to a consumed wire enum (e.g. a new `DomainStatusKind`) and the bindings regenerate
- **THEN** the corresponding `satisfies Record<Enum, _>` map fails `tsc` until the new variant is assigned —
  no status/condition can reach the UI without a Domain decision

#### Scenario: inboxSeverity branches on the budget cause and agrees with the wire flag
- **WHEN** `inboxSeverity` classifies an `Escalation`
- **THEN** `cause === Budget` yields an FYI severity (distinct from a `MaxRounds`/`Dead` escalation's needs-you
  severity), and the needs-you/FYI axis agrees with the authoritative `InboxEntry.needs_you` (a mismatch is a
  drift bug the tests catch)

### Requirement: Treatments are role-token identifiers proven to exist in @theme
A Domain `Treatment` SHALL be a **role-token identifier** (a member of a `ColorRole` union **generated from
`styles.css` `@theme`** — the `--color-*` semantic role names), NOT a raw Tailwind class string and NOT the
lossy 4-tone chip key. A **drift gate** (the frontend analogue of the wire drift gate) SHALL assert the
generated `ColorRole` union matches `@theme` and that every `Treatment` value is a real `ColorRole`, so a
renamed/removed token fails CI rather than shipping an unstyled status. Domain returns role names only; the
View layer (change 3) resolves a role → utility classes and may bucket to the 4-tone chip fill — the
`domain ⊀ view` boundary holds because the shared vocabulary is `@theme`, not a module.

#### Scenario: A treatment naming a non-existent token fails the drift gate
- **WHEN** a `Treatment` references a role token that `@theme` does not define (typo or removed token)
- **THEN** the `ColorRole` drift gate fails CI — the precise full role is preserved (Stalled ≠ Blocked ≠ Dead,
  not collapsed to one "danger" bucket)

### Requirement: The ComposerState and DockSource discriminated unions and their derivations
The Domain SHALL define `DockSource = AgentRun{run, runState, awaiting, stream} | OrchestratorSurface{warLog,
affordances, inbox}` and `dockSourceFor(entity, roster)` yielding `AgentRun` **iff** an inhabiting run's role ∈
{Captain, Engineer, Reviewer, Scout, ConflictResolver, BoardMember} (`RootOrc`/`ProjectOrc` are excluded — they
are never launched; never synthesize a fake transcript), else `OrchestratorSurface`. Because the Domain is
gateway-free and stream-free, `dockSourceFor` SHALL decide only the **identity** (which arm; for `AgentRun`,
the inhabiting run + its `runState` from the roster); the **`awaiting` and `stream`** fields are **hydrated by
the gateway** (the per-run `AwaitingKind` fold + the AgentStream ring) — the spec's `AgentRun` shape is the
composed result, not what the pure Domain function returns alone. It SHALL define the
`ComposerState` union with arms `OrchestratorDirective | WorkerLive | WorkerIdle | AwaitingText | AwaitingChoice
| Stalled | Dead`, derived by `composerStateFor(runState, awaitingKind?, role, runPresent)` — **total and
`never`-defaulted on both `RunState` and `AwaitingKind`**. The **send command is split by modality**: Working/
Idle/Question → `SendPrompt{text}` (free text); Permission/Menu → `AnswerPrompt{PromptAnswer}` (typed
affordances — Permission→Approve|Deny, Menu→Choice{index}; never a free-text box into a menu); **`Unknown`/null
await → `AwaitingText`** (safe superset). `OrchestratorDirective` (Hub/Project — no inhabiting run) exposes
command affordances only, **no free-text send**. `Halt` is the Live→Stopped edge (WorkerLive/Stalled);
"You · took over" is a derived view tag, not a composer arm.

#### Scenario: A permission await surfaces typed answers, a question surfaces free text
- **WHEN** a run is `Awaiting` with `AwaitingKind = Permission` (resp. `Question`)
- **THEN** `composerStateFor` yields `AwaitingChoice` exposing `Approve|Deny` via `AnswerPrompt` (resp.
  `AwaitingText` sending free text via `SendPrompt`); an `Unknown` await yields `AwaitingText`

#### Scenario: Hub/Project are non-conversational
- **WHEN** `dockSourceFor` is called for a Workspace (Hub) or Project entity with no inhabiting agent run
- **THEN** it yields `OrchestratorSurface` (War Log + affordances + inbox) and the composer is
  `OrchestratorDirective` — no transcript, no free-text send

### Requirement: The supporting Domain derivations the surfaces depend on
The Domain SHALL additionally provide, as pure total functions: the **roster derivation** (which run inhabits
an `EntityRef`; the bead merge-state from `MergeState` + a live ConflictResolver `RosterEntry`), the
**reach-mode target** (§9 Native vs Reach — `dockSourceFor(reachTarget ?? nativeNode)`), the **lifecycle-rail
node-state** (`railNodeStates(orderedPhases, currentPhase)` → done|active|pending — data-driven, never a
hard-coded count), and the **idempotency-key rule** (a fresh ULID per distinct user intent, reused on retry).
The branded **`ChromeLabel`** type and the closed **`ChromeTerm`** union (the relabelable chrome nouns) SHALL
be defined here so machine-truth strings (ids/paths/statuses/branches) are structurally incapable of entering
the Fantastical relabel map (which lives in the gateway).

#### Scenario: The rail node-state is data-driven
- **WHEN** `railNodeStates` is given a goal's ordered phases and current phase
- **THEN** each node resolves to done/active/pending from its index relative to the current phase — for any
  ordered phase list, not a fixed 8

#### Scenario: A machine-truth string cannot be relabeled
- **WHEN** code attempts to pass a `BeadId`/path/status into the relabel boundary
- **THEN** it fails to type-check (only a `ChromeTerm` is accepted), so statuses/ids/paths are provably never
  remapped

