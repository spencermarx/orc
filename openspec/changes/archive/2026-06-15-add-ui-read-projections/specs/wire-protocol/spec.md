## ADDED Requirements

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

## MODIFIED Requirements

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
