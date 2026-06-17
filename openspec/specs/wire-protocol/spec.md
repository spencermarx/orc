# wire-protocol Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-0-foundation. Update Purpose after archive.
## Requirements
### Requirement: Typed message envelope
The wire envelope SHALL remain a single typed `ClientMessage`/`ServerMessage` discriminated union, extended so
the UI can observe round-bearing status, correlate its commands with their effects, and recover from lag:
- Wire types that carry domain status (`BeadView`, `BeadStatusSet`) SHALL use the **round-bearing
  `DomainStatus`**, not the round-erased `DomainStatusKind` — a direct-cutover shape change (the erasure is
  deleted). (The view/projection ownership of this shape lives in `read-projections`; this requirement is the
  wire-envelope consequence.)
- The **`Delta`** SHALL carry an **optional `caused_by` provenance field** — a distinct **`CorrelationId`**
  (minted at a cascade root from the originating `Command.id`; **NOT** the `idempotency_key`, which a
  `Duplicate` redelivery shares) — for the **War Log / activity feed** to attribute an event to the action
  that caused it. It is **provenance, not a UI reconciliation contract**: read-your-writes is served by the
  synchronous `CommandResult{Applied|Rejected|Duplicate}` (the client invalidates and refolds on `Applied`,
  rolls back on `Rejected`) — the localhost daemon's deltas are near-instant and authoritative, so there is
  **no optimistic "wait for the full set of `caused_by` deltas"** contract (it would have no honest
  terminator). The id is threaded **only through the imperative-shell cascade driver** (the api-layer
  post-commit re-feed under the connection lock), **never through the pure engine fold**, and **never** as a
  payload field inside `EventKind` (it is a sibling metadata column on `activity_log`, inert to the fold, so
  rebuild-equals-incremental holds). Events not rooted in a command (liveness, agent output, autonomous
  re-evaluation) carry no `caused_by`.
- The **`ServerMessage`** SHALL include the **`Resync`** variant (above).

#### Scenario: A command's effects are attributable in the War Log
- **WHEN** the client sends `Approve{on}` (rooted at correlation C) and the api cascade releases the gate and
  re-feeds the fold to a bead status change and a dispatch
- **THEN** each resulting Fleet `Delta` carries `caused_by = C` for the War Log to attribute the fan-out to
  the approval; read-your-writes is confirmed by the synchronous `CommandResult` (not by waiting on the delta
  set); a later async agent-output delta carries no `caused_by`

#### Scenario: The envelope round-trips the new shapes
- **WHEN** the wire types are regenerated
- **THEN** the drift gate, round-trip, and `never`-default tests pass for the `DomainStatus` shape change, the
  `Delta.caused_by` field, and the `Resync` + new `EventKind` variants

### Requirement: Generated, drift-gated wire types
The TypeScript wire types SHALL be generated from the Rust source of truth via `ts-rs`, and CI SHALL fail
on any drift between the regenerated output and the committed types; round-trip and `never`-default
serialization tests SHALL verify correctness in both directions.

#### Scenario: Drift fails the build
- **WHEN** the Rust wire types change without regenerating the TypeScript output
- **THEN** the drift gate fails CI

#### Scenario: Round-trip holds both directions
- **WHEN** a value is serialized in Rust and deserialized in TypeScript (and vice versa)
- **THEN** the decoded value equals the original and no unknown variant falls through to a default

### Requirement: Subscriptions with monotonic resume
Topic subscriptions SHALL deliver an initial snapshot followed by deltas ordered by a
**per-`(project, topic)`** monotonic sequence number that also serves as a resume cursor. The project
scope SHALL be carried on **`Subscribe` and on `Snapshot`/`Delta`** (a client cannot demux two projects'
independent sequence spaces otherwise), with **one subscription per `(project, topic)` pair, each carrying
its own `from` cursor**, honored against the durable per-`(project, topic)` cursor store. A client that
reconnects with its cursors SHALL resume **every** subscribed project's stream — never only the system
project's — with no lost or duplicated deltas, **including across a daemon restart**. Per-client resume
bookkeeping SHALL be keyed per pair (no single scalar cursor across pairs).

#### Scenario: Reconnect resumes from cursor
- **WHEN** a subscribed client disconnects and reconnects supplying its last sequence number for a
  `(project, topic)` pair
- **THEN** it receives exactly the deltas after that sequence for that pair, with none lost and none duplicated

#### Scenario: A two-project client resumes both streams, across restart
- **WHEN** a client subscribed to two projects reconnects with its per-`(project, topic)` cursors — and
  separately, reconnects after a daemon restart
- **THEN** both projects' streams resume exactly after their cursors (demuxable via the project scope on
  each `Snapshot`/`Delta`), with no gap and no duplicate

### Requirement: Command idempotency
Every `Command` SHALL carry an idempotency key, and re-delivery of a command with a key already applied
SHALL NOT apply it a second time.

#### Scenario: Duplicate command applied once
- **WHEN** the same command (same idempotency key) is delivered twice
- **THEN** its effect is applied exactly once and the second delivery returns the original result

### Requirement: Multi-client fan-out with backpressure
Backpressure SHALL remain bounded per client, and a drop SHALL no longer be silent: when a per-connection
buffer is full and a delta is dropped, the connection's lag is recorded **per `(project, topic)`** and the
server SHALL emit a `Resync` for that exact pair (consuming the existing-but-unread `Hub` lag tracking), so a
throttled client deterministically recovers (Fleet: replay from cursor; AgentStream: honest gap) rather than
diverging undetectably.

#### Scenario: Backpressure drops are recoverable per pair, not silent
- **WHEN** a chatty fleet outpaces a slow client and a delta on one `(project, topic)` is dropped
- **THEN** that pair is marked lagged and a `Resync` naming it is sent; the bounded buffer is respected and
  the client recovers that pair specifically

### Requirement: Localhost-only bind with auth handshake
The server SHALL bind to `127.0.0.1` only and SHALL require an origin/token handshake before serving
commands or subscriptions; remote/network exposure is out of scope for this phase.

#### Scenario: Non-localhost or unauthenticated connection rejected
- **WHEN** a connection originates from a non-loopback address or presents no valid token
- **THEN** the handshake is rejected and no command or subscription is served

### Requirement: Live deltas for cost, plan, and review verdict
The Fleet `EventKind` set SHALL gain the deltas that keep live UI surfaces current, each with a companion
`*Tag` + `ALL` and generated via `ts-rs` under the drift gate + round-trip + `never`-default tests:
- **`CostUpdated{scope: EntityRef, spend: CostFigure, tokens}`** — emitted on a **bounded low cadence (~10s,
  never per-token)** matching the deployed cost-ingest cadence, so the meter updates live. The delta carries
  **spend + tokens only**; the **cap/threshold ride the `Cost{scope}` query result, not the delta** (caps are
  near-static config and must not be re-shipped on a high-frequency stream).
- **`PlanRevised{goal, plan: Plan}`** — emitted **after** the plan artifact write completes (so a fold never
  references an unreadable artifact), carrying the structured plan (the client renders `plan.md` from it).
- **`ReviewVerdictReached{…, verdict: ReviewVerdict}`** — emitted when a reviewer returns a verdict, so the
  Session shows "Changes requested · round N" (today `ReviewVerdict` is an internal marker, never on the wire).

Because one cost turn rolls up to several scopes (Run → Bead → Goal → Project → Workspace), the project-scope
(and, where applicable, goal/bead-scope) `CostUpdated` deltas SHALL be emitted so a project-scope meter moves
on any contained ingest. **Workspace-scope cost is cross-project** and therefore has no single project to key
a per-`(project, topic)` `Seq` space; the workspace rollup SHALL be served by the `Cost{Workspace}` query
(and, if streamed, ride the designated system-project topic) rather than a per-project Fleet delta.

#### Scenario: The cost meter updates live without re-shipping caps
- **WHEN** cost is ingested for a bead
- **THEN** a `CostUpdated` delta (spend + tokens) is broadcast at the bounded cadence for the bead's project
  scope, the subscribed meter folds it, and the cap/threshold are read once from the `Cost` query — not
  re-sent per delta

#### Scenario: A reviewer verdict reaches the Session
- **WHEN** a reviewer returns "changes requested" in round 1
- **THEN** a `ReviewVerdictReached` delta carries the `ReviewVerdict` + round, and the Session renders it

### Requirement: A lagged subscriber is told to resync, with honest per-topic semantics
The server SHALL signal a subscriber when its stream has lagged (a broadcast dropped on a full per-connection
buffer) by sending a **`Resync{project, topic, from}`** server message naming the affected `(project, topic)`
pair. To name the pair, the `Hub` lag flag SHALL be tracked **per `(project, topic)`**, not as a single
per-connection bool. Resync semantics are **per topic**: for **`Fleet`** (durable), the client re-`Subscribe`s
from its last cursor and the daemon replays the missed deltas via the activity log; for **`AgentStream`**
(ephemeral, never persisted), Resync means "terminal output was missed and cannot be replayed" — the client
re-renders from current pane state / accepts the gap with an honest "reconnected" seam, never a false-complete
buffer. This consumes the deployed-but-unread lag signal (`Hub::is_lagged`), closing the silent drop; client-
side `Seq` gap-detection remains a complementary backstop.

#### Scenario: A Fleet gap is replayed; an AgentStream gap is honestly surfaced
- **WHEN** a connection lags and a `Fleet` delta is dropped
- **THEN** `Resync{project, Fleet, from}` is sent and the client re-subscribes from its cursor, replaying the
  missed deltas
- **WHEN** instead an `AgentStream` chunk is dropped
- **THEN** `Resync{project, AgentStream{run}, from}` is sent and the client shows a "reconnected" seam (the
  ephemeral bytes are gone — no false-complete scrollback)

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

