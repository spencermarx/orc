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
{Captain, Engineer, Reviewer, Scout, ConflictResolver, BoardMember} (`RootOrc`/`ProjectOrc` excluded), else
`OrchestratorSurface`; `dockSourceFor` (gateway-free) decides identity + `runState` only, the gateway hydrates
`awaiting`/`stream`. It SHALL define the `ComposerState` union with arms `OrchestratorDirective | WorkerLive |
WorkerIdle | AwaitingText | AwaitingChoice | Stalled | Dead`, derived by `composerStateFor(runState,
awaitingKind?, role, runPresent)` — total and `never`-defaulted on both `RunState` and `AwaitingKind`. The
**send command is split by modality**: Working/Idle/Question → `SendPrompt`/`ProvideAnswer` (free text);
Permission/Menu → `AnswerPrompt{PromptAnswer}`; `Unknown`/null await → `AwaitingText` (safe superset).

The **`AwaitingChoice` arm SHALL carry enumerated choices** — `answers: readonly { label: string; answer:
PromptAnswer }[]` — rather than a tag-only option, so a faithful typed affordance can be rendered (the prior
`{answer: "Choice"}` could not name a menu index). **Permission** populates `[{label:"Approve", answer:Approve},
{label:"Deny", answer:Deny}]` (derivable). **Menu** options are **not on the wire** (`AgentAwaitingInput` carries
only the `AwaitingKind`); the arm's type is ready for them, but populating Menu choices requires a backend
read-projection addition (escalated as a follow-up) — the Domain SHALL NOT fabricate menu options, and a Menu
await SHALL NOT silently degrade to free-text into a menu.

#### Scenario: AwaitingChoice carries enumerated typed answers
- **WHEN** a Permission await is derived
- **THEN** `AwaitingChoice.answers` is `[{label:"Approve", answer:Approve}, {label:"Deny", answer:Deny}]`, each
  carrying a real `PromptAnswer` the `Composer` can fire via `AnswerPrompt` — not a tag-only `Choice`

#### Scenario: Menu options are awaited from the wire, never faked
- **WHEN** a Menu await is derived but the wire carries no options
- **THEN** the arm models the Menu shape with no fabricated choices (the options await the escalated backend
  read-projection addition) — it does not degrade to a free-text box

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

