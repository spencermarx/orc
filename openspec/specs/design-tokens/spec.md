# design-tokens Specification

## Purpose
The design-token contract for the Orc frontend: a two-tier, dark-only Tailwind v4 `@theme` (raw palette →
semantic role aliases) hand-ported from the Design Specification §2–4, complete for the orchestration
surfaces (a named role token per `RunState`/`AwaitingKind`/`DomainStatusKind`/`ConditionKind`/`ConditionCause`
/`CostFigure` variant), with green reachable only through role-doors, self-hosted fonts, and a perf budget.
It is the value-bearing foundation every later frontend change binds to — never inventing a hex.
## Requirements
### Requirement: A two-tier Tailwind v4 @theme token system, hand-ported from the design SoT
The design system SHALL define its tokens as a **two-tier Tailwind v4 `@theme`** in `app/src/styles.css`: a
**raw palette tier** (theme-invariant value names carrying the literal SoT values) and a **semantic role
tier** (role-named aliases pointing at raw tokens). **Application/component code SHALL reference only the
semantic tier** — never a raw palette token and never a literal color. **All tokens that must generate Tailwind utilities
SHALL use the recognized Tailwind v4 `@theme` namespaces** so the utilities actually exist: the semantic
color tier — including the orchestration state/condition/budget/cost/resilience roles — SHALL be named
`--color-*` (e.g. `--color-state-stalled`, `--color-cond-needs-you`, `--color-budget-alert`,
`--color-cost-unavailable`, `--color-seam-reconnect`, consistent with the green role-doors `--color-live`
etc.), radii `--radius-*`, the type scale `--text-*`, and motion `--animate-*`. (Arbitrary namespaces like
`--state-*` do NOT generate utilities in Tailwind v4 and are forbidden for utility-bearing tokens.) The
values SHALL be **hand-ported**
from the Design Specification §2–4 (matching the reference `hifi.css`): surfaces (`#060607` canvas, `#0a0a0b`,
`#0d0d0f`, `#0f0f12`, `#1a1a1d`), seams (`rgba(255,255,255,.055/.10/.16)`), ink ramp (`#e8eaed/#9096a0/
#646a73/#42474f`), accent green (`#5bd06b`, bright `#82e592`), status (amber `#e0af68`, red `#ec6a5e`, blue
`#7aa2f7`), the compressed type scale (9.5–14px; weights 400/500/550/600), radii (the §4 four-step ramp:
control 6 · input 7 · card/panel 8 · modal 11 — `hifi.css`'s 9px card radius is a superseded value,
overridden to 8px in the same file, so it is intentionally not a token), and motion
keyframes (`orcblink` 1.15s, `orcpulse` 2.4s, 120ms transitions). The design system SHALL NOT be **generated**
from `hifi.css` (a throwaway prototype export, never imported); a one-time **token-parity test** SHALL assert
every token resolves to its Design-Spec value. `styles.css` SHALL hold **only** `@theme` / `@keyframes` /
`@layer base` — no hand-rolled class definitions, no `[data-*]` cascade overrides.

#### Scenario: Components consume semantic roles; the parity test guards the values
- **WHEN** the token system is built and a component is styled
- **THEN** it references semantic role tokens (e.g. `bg-surface-panel`, `text-ink`, `border-seam`), never a
  raw palette token or a hex/rgb literal, and the token-parity test passes against the Design Spec §2–4 table

### Requirement: The token system is dark-only now, structured so light is an additive remap
The shipped theme SHALL be **dark only**; `@custom-variant dark` SHALL be declared as the reserved seam for a
future light theme. A Phase-8 light theme SHALL be addable as a **remap of the semantic role tier alone**
(the ~20 role aliases), requiring **zero changes to raw palette tokens or component code**. This change SHALL
NOT ship a second palette, a runtime theming engine, or a `[data-theme]` switch (deferred to Phase 8); only
the two-tier structure + the dark default + the declared variant seam.

#### Scenario: Light is additive, not a rewrite
- **WHEN** (in a future phase) a light theme is introduced
- **THEN** it remaps the semantic role aliases under a light variant and no component or raw token changes —
  proving the indirection earned its place

### Requirement: The semantic role tier is complete for the orchestration surfaces
The semantic role tier SHALL provide a **named token for every status/condition semantic** the operator
surfaces render, so that a Domain status→treatment map (change 2) can be **total** (`satisfies Record<Enum,
Token>`, making a new wire enum variant a compile error until it is assigned a token) and a primitive
(change 3) always binds a token rather than inventing a color. Tokens are `--color-*`-namespaced (above). The
set SHALL cover every variant of these wire enums, with **distinct tokens where the base palette conflates
semantics**:
- liveness (`RunState` = Idle | Working | Awaiting | Stalled | Dead): `--color-state-idle`,
  `--color-state-working` (= live), `--color-state-awaiting`, **`--color-state-stalled` ≠ `--color-state-dead`**
  (recoverable vs terminal — §28);
- await modality (`AwaitingKind` = Permission | Question | Menu | Unknown — the enum that actually carries the
  distinction, NOT `RunState`): **`--color-await-question`** (free-text answer) ≠ **`--color-await-choice`**
  (the typed Permission/Menu answer; `Menu`+`Permission` share it), with `Unknown` covered by a neutral
  fallback (`--color-await-question` or a dedicated neutral) so `Record<AwaitingKind, Token>` is total;
- work status (`DomainStatusKind`, 8): building/reviewing/question/blocked/resolving roles, plus the neutral
  states (pending/paused/done) which **may share a neutral token** (a total map allows shared values); the
  warm-amber bead-attention background `--color-attention-tint` is **distinct from `--color-status-blocked`**
  (red);
- conditions (`ConditionKind`, 10): the **`--color-cond-needs-you` / `--color-cond-fyi` / `--color-cond-ack`**
  severity split (so `PlanInvalidated`/`Capacity`/`BudgetAlert`/`GoalComplete` never inflate "needs you");
- condition cause (`ConditionCause` = MaxRounds | ConflictUnsettled | OutOfScope | Dead | Budget) — explicitly:
  `Budget` → the budget tokens; `Dead` → `--color-state-dead`; `MaxRounds`/`ConflictUnsettled`/`OutOfScope` →
  `--color-cond-needs-you` (escalation). The mapping is stated so `Record<ConditionCause, Token>` is provably
  total;
- budget: **`--color-budget-alert` (soft FYI) ≠ `--color-budget-overcap` (hard-cap meter amber)**;
- cost honesty (`CostFigure`): `--color-cost-known`, `--color-cost-estimated`, **`--color-cost-unavailable`**
  ("no telemetry · ‹harness›" — muted, never a colored/zero value);
- a **focus ring** (`--color-ring-focus`, keyboard-first — NOT green, to respect green-discipline);
- resilience (R8/R9): `--color-seam-reconnect`, `--color-shell-degraded`.

`LifecyclePhase` node states (done/current/future), `AgentRole` tags, and `Harness` identity are NOT assigned
status hues here (the spec renders them via the ink ramp + the `--color-phase-active` door + mono labels +
the live/blue nub convention, not a per-variant color) — explicitly deferred to their rendering primitives.

#### Scenario: Every agent/condition state has a distinct token and maps total
- **WHEN** a Domain map (change 2) does `satisfies Record<RunState, Token>` / `Record<AwaitingKind, Token>` /
  `Record<DomainStatusKind, Token>` / `Record<ConditionKind, Token>` / `Record<ConditionCause, Token>`
- **THEN** every variant resolves to a token (Stalled≠Dead, await-question≠await-choice incl. Unknown,
  soft-BudgetAlert≠hard-cap, FYI≠needs-you≠ack are each separable), each map is exhaustive (a missing
  assignment fails to compile), and a future wire variant forces a new token assignment

### Requirement: Green is reachable only through role-doors (structural green-discipline)
Green SHALL be exposed **only** through role-named tokens — `--color-live`, `--color-primary-action`,
`--color-stream-success`, `--color-phase-active` — and SHALL NOT be published as a generic color utility
surface. The `cva` status/tone vocabulary (see `frontend-architecture-enforcement`) SHALL have **no green
value in its codomain** for status / needs-you / chip tones. This makes the anti-slop "green only for
live/active/primary" rule **structural** (un-typeable to violate), not merely a lint convention.

#### Scenario: Green cannot land on a non-live element
- **WHEN** a (later) author styles a "needs you" or decorative element
- **THEN** there is no green token or tone-variant available to them — green is reachable only via the four
  live/primary/success/active-phase role-doors

### Requirement: Fonts are self-hosted (local-first)
Inter and JetBrains Mono SHALL be **self-hosted** (bundled `@font-face` / a vendored font package), declared
in `@layer base`. The design SHALL NOT load fonts from a remote CDN (the reference `hifi.css`'s Google-Fonts
`@import` is removed) — the app is local-first and must render with no network dependency.

#### Scenario: The app renders its type offline
- **WHEN** the app runs with no network
- **THEN** Inter (chrome) and JetBrains Mono (machine truth) render from bundled fonts, with no CDN request

### Requirement: A recorded perf budget
The change SHALL record a Phase-4 **perf budget** for the foundation: a bundle-size ceiling for the
design-system/tooling layer and the recorded token-pipeline decision (hand-port). The budget is a tracked
acceptance figure that later frontend changes must not silently blow.

#### Scenario: The budget is recorded and checked
- **WHEN** the foundation is built
- **THEN** a documented bundle-size ceiling exists and CI surfaces the design-system layer's size against it

