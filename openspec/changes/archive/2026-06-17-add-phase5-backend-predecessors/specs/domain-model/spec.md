## ADDED Requirements

### Requirement: Awaiting detail carries the menu's options

The domain model SHALL carry an **`AwaitingDetail`** discriminated union — `Permission | Question |
Menu{options: Vec<MenuOption>} | Unknown` — as the carrier of *what an agent is awaiting*, with the menu's
options living **only** inside the `Menu` arm so that options for a non-`Menu` await are
**unrepresentable** (not a parallel-empty-vector validated at runtime). `MenuOption` SHALL carry
`{index: u32, label: String}`, the `index` pairing with the deployed `PromptAnswer::Choice{index}`. The
narrow `AwaitingKind` (`Permission | Question | Menu | Unknown`) SHALL remain the `Copy` classification
discriminant (its `is_answerable()` and the `PaneLifecycle::Awaiting{kind}` discriminant are unchanged),
and `AwaitingDetail` SHALL expose a **total** `kind() -> AwaitingKind` (one arm each) so the two never
fork — pinned by a test. The carrier types (`LivenessFact::AwaitingInput`, `AgentObservation::AwaitingInput`,
`EventKind::AgentAwaitingInput`) carry `AwaitingDetail`; the old `{kind}`-only carrier shape is deleted
(direct cutover).

#### Scenario: A menu await carries its options; other kinds cannot

- **WHEN** the domain model and generated wire types are inspected
- **THEN** `AwaitingDetail::Menu` carries a `Vec<MenuOption{index,label}>`, constructing a `Permission`,
  `Question`, or `Unknown` await with options is a compile error, and `AwaitingDetail::kind()` is total over
  the four kinds

### Requirement: Streamed terminal output is a branded byte stream

The domain model SHALL carry a branded **`TerminalBytes`** newtype for an agent's streamed terminal output —
documented as **raw terminal bytes including SGR/CSI escape sequences, rendered through a VT parser, and
valid UTF-8 by construction** — and `EventKind::AgentOutput` SHALL carry `bytes: TerminalBytes` in place of
the deployed `chunk: String`. The rename is a **direct cutover** (no dual-kept field), making the
meaning-change from normalized capture text to raw VT bytes explicit at the type boundary rather than via a
comment or banner. `TerminalBytes` remains absent from the durable store (terminal bytes live only in the
`pipe-pane` logs).

#### Scenario: Terminal output is a distinct branded type, not a bare String

- **WHEN** `EventKind::AgentOutput` is inspected
- **THEN** it carries `bytes: TerminalBytes` (the branded raw-VT-byte type), the deployed `chunk: String`
  field no longer exists, and the generated wire type reflects the brand

### Requirement: Goals carry a planning seed

A `Goal` SHALL carry an optional **`planning_seed`** (free text) — the board's planning input (the user's
direction or pasted plan), **distinct from the goal's display `name`** — set at `CreateGoal`, carried on
`GoalCreated`, and persisted on the goal row. A `None` seed is the valid Draft (compose-from-scratch) state.
The seed SHALL NOT be conflated with `name`: the name is a short label; the seed may be a multi-paragraph
plan.

#### Scenario: The seed is a first-class field distinct from the name

- **WHEN** a goal is created with a short `name` and a multi-paragraph `planning_seed`
- **THEN** the `GoalCreated` event and the goal write model carry both independently — the name stays a
  label and the full seed is preserved (not truncated into the name)
