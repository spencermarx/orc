## MODIFIED Requirements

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
