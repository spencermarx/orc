# wire-protocol Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-0-foundation. Update Purpose after archive.
## Requirements
### Requirement: Typed message envelope
The daemon↔UI protocol SHALL define a single typed envelope with three message kinds — `Command`
(correlated request/response), `Query` (snapshot read), and `Subscribe`/`Event` (snapshot-then-delta on a
topic) — expressed as discriminated unions mirrored on both the Rust and TypeScript sides so each side
narrows exhaustively.

#### Scenario: Each message kind round-trips with exhaustive narrowing
- **WHEN** a message of each kind is serialized on one side and deserialized on the other
- **THEN** it deserializes to the matching variant
- **AND** an exhaustive switch/match over the message kind has no catch-all arm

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
The server SHALL support multiple concurrent clients (browser, native shell, and future mobile) with
independent per-client cursors, and SHALL apply backpressure (bounded per-client buffers with flow
control) so that a slow client can neither stall other clients nor exhaust server memory.

#### Scenario: Slow client does not stall others
- **WHEN** one subscribed client stops reading while others keep reading
- **THEN** the slow client is throttled (bounded buffer) and the other clients continue to receive deltas without delay

### Requirement: Localhost-only bind with auth handshake
The server SHALL bind to `127.0.0.1` only and SHALL require an origin/token handshake before serving
commands or subscriptions; remote/network exposure is out of scope for this phase.

#### Scenario: Non-localhost or unauthenticated connection rejected
- **WHEN** a connection originates from a non-loopback address or presents no valid token
- **THEN** the handshake is rejected and no command or subscription is served

