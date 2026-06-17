## ADDED Requirements

### Requirement: Phase-5 predecessor wire shapes are generated and drift-gated

The wire protocol SHALL carry the Phase-5 predecessor additions, each generated from the Rust source of
truth via `ts-rs` with its companion `*Tag` + `ALL` where applicable, and each verified by the drift gate +
round-trip + `never`-default tests in this change (the regenerated `protocol/bindings/` committed here, not
deferred):

- **`EventKind::AgentAwaitingInput`** SHALL carry **`detail: AwaitingDetail`** (the menu-option-bearing
  union from `domain-model`) in place of the deployed `kind: AwaitingKind` — so a `Menu` await reaches the
  UI with its renderable options (direct cutover of the `{kind}` shape).
- **`EventKind::AgentOutput`** SHALL carry **`bytes: TerminalBytes`** (the branded raw-VT-byte type) in
  place of the deployed `chunk: String`.
- **`EntityCommand::CreateGoal`** and **`EventKind::GoalCreated`** SHALL carry **`planning_seed:
  Option<String>`** (the board's planning input, distinct from `name`).
- **`QueryKind`** SHALL gain **`RecentActivity{project: ProjectId, limit: u32}`** with the matching
  **`QueryResultKind::RecentActivity{items: Vec<ActivityRow>}`**, both added to their `*Tag::ALL`
  exhaustiveness arrays, where **`ActivityRow{topic: Topic, seq: Seq, event: EventKind, caused_by:
  Option<CorrelationId>}`** mirrors the live `Delta` payload (minus the redundant project) so the same
  War-Log reducer folds both the cold seed and the live stream.

#### Scenario: The new shapes round-trip and the drift gate holds

- **WHEN** the wire types are regenerated and the contract tests run
- **THEN** the drift gate, round-trip, and `never`-default tests pass for `AgentAwaitingInput{detail}`,
  `AgentOutput{bytes}`, `CreateGoal`/`GoalCreated` `planning_seed`, and the `RecentActivity` query/result +
  `ActivityRow` — and `QueryTag::ALL`/`QueryResultTag::ALL` include `RecentActivity`

#### Scenario: A menu await reaches the wire with its options

- **WHEN** an agent presents a numbered menu and the supervisor observes it
- **THEN** the broadcast `AgentAwaitingInput` delta carries `detail = Menu{options: [{index, label}, …]}`,
  decodable on the TypeScript side as the menu the UI renders — not a bare `kind`
