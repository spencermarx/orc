## MODIFIED Requirements

### Requirement: The fold reducer is pure and folds the two topics by their durability

The Snapshot/Delta fold SHALL be a **pure reducer** (`fold(state, ServerMessage) → state'`) so it is unit-
testable over synthetic frames with no socket. It SHALL seed cache from `QueryResult` and fold ordered
`Delta.event` (the `EventKind` union) forward per `(project, topic)`. **Fleet** is durable/resumable (folded
into the projection + the War-Log); **AgentStream** is ephemeral, a **bounded client ring**, non-resumable —
on reconnect it shows an honest "reconnected" seam, **never a false-complete buffer**. The gateway SHALL fold
the latest **`AwaitingKind`** per run (from `AgentAwaitingInput`) into the `AgentRun` source so `AwaitingChoice`
is reachable. The War-Log SHALL be a projection of folded Fleet events carrying their **`caused_by`** as
**provenance** (grouping a command's fan-out) — **not** a read-your-writes contract; read-your-writes is the
synchronous `CommandResult`.

The War-Log SHALL additionally be **cold-seeded** (the BF-3 consumption): on a `(project, Fleet)` subscribe
the gateway SHALL issue `RecentActivity{project, limit}` and fold each returned **`ActivityRow{topic, seq,
event, caused_by}`** into the **same War-Log projection** the live stream folds into (one projection, one
entry shape — the cold seed and the live tail share it). Because the cold seed is a **backfill of older
entries** (the recent tail, whose `seq` is below the live head/cursor), it SHALL NOT be routed through the
forward resume cursor (`seq <= cursor → no-op`, which would discard every backfilled row); instead the War-Log
append SHALL be made **idempotent and order-preserving**: the projection SHALL track `(topic, seq)` membership
(the per-`(project, Fleet)` sequence the live `Delta` carries, **NOT** the internal `log_seq`) and **skip** a
row already present, and SHALL **merge-insert by `seq`** so a cold seed arriving **after** live deltas (the
gateway issues `Subscribe` + `Query` concurrently, so live may land first) cannot invert the oldest→newest
order. The live append path SHALL adopt the same `(topic, seq)` idempotence so a cold/live overlap collapses
to **exactly one** entry in either arrival order — no duplicate, no dropped live seam. So the deployed
OrchestratorSurface dock renders the seeded recent tail on cold load rather than an empty "No recent activity
yet".

The reducer SHALL be exercised by the deterministic unit lane (gap / out-of-order / duplicate / Resync-mid-
stream / ephemeral-reconnect-seam / caused_by pass-through / **RecentActivity cold-seed + cold/live
`(topic,seq)` dedup**); the real socket SHALL be exercised at the **node level against the real `fake-agent`
daemon** (no Chromium, `wait_until`, no sleeps).

#### Scenario: AgentStream loss-on-reconnect is honest

- **WHEN** an AgentStream chunk is dropped and the socket reconnects
- **THEN** the bounded ring shows a "reconnected" seam (the ephemeral bytes are gone) — it does not fabricate a
  complete scrollback

#### Scenario: The fold is proven both ways

- **WHEN** the test suite runs
- **THEN** the pure reducer passes deterministic synthetic-frame cases AND the real transport connects/resumes
  against the real `fake-agent` daemon

#### Scenario: The War-Log cold seed is idempotent and order-preserving in either arrival order

- **WHEN** the gateway issues `RecentActivity{project, limit}` on a `(project, Fleet)` subscribe and a live
  Fleet `Delta` whose `(topic, seq)` overlaps a seeded `ActivityRow` arrives — whether the live delta arrives
  **before** or **after** the cold seed
- **THEN** the War-Log contains **exactly one** entry for the overlapping event (deduped by `(topic, seq)`,
  not `log_seq`), all entries are ordered oldest→newest (a late seed is merge-inserted, never blind-appended
  after newer live rows), no live seam is dropped, and the cold dock renders the seeded tail instead of
  "No recent activity yet" — with no duplicate and no dropped live seam
