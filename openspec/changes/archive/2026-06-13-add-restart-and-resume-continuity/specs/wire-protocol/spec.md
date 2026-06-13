## MODIFIED Requirements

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
