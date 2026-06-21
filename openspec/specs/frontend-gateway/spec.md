# frontend-gateway Specification

## Purpose
The thin anti-corruption boundary between the daemon's wire protocol and the UI: the SOLE importer of
`@orc/protocol` *values*, owning the real localhost WebSocket transport (handshake / reconnect-with-resume /
`Seq` gap-detection / `Resync`), the pure Snapshot/Delta fold (the run roster, the per-run `AwaitingKind`, the
`caused_by` → War-Log projection incl. the BF-3 `RecentActivity` cold seed), standing point-query issuance, and
the Fantastical relabel map — exposed as a framework-agnostic `subscribe`/`getSnapshot` observable (zero React)
that the `hooks/` layer adapts via `useSyncExternalStore`. It builds no parallel DTO hierarchy.
## Requirements
### Requirement: A thin anti-corruption gateway — the sole importer of protocol values, no DTO hierarchy
The gateway (`app/src/gateway/**`) SHALL be the **only** layer importing `@orc/protocol` **values** (the
dep-cruiser rule from change 1, kept armed + fixture-proven; the protocol barrel is `export type *` today, so
change (2) imports types only and the rule stays dormant-but-correct). The gateway SHALL import the ts-rs wire
types **directly as the domain types** — it SHALL NOT build a parallel/isomorphic DTO type hierarchy (a mapper
whose output is structurally identical to its input is forbidden). The gateway's legitimate membership is
exactly: the WS transport; the Snapshot/Delta fold; the per-run `AwaitingKind` fold; the `caused_by` → War-Log
projection; `CommandResult` surfacing; and the Fantastical relabel map. Anything beyond that is the
DTO-remapper anti-pattern.

#### Scenario: No isomorphic DTO twin is introduced
- **WHEN** the gateway adapts a wire type for the UI
- **THEN** it computes *new* information (a derivation/fold/relabel), never a field-renamed copy of a wire type;
  the dep-cruiser type/value boundary stays green

### Requirement: The real WS transport with reconnect, Resync, and Seq gap-detection
The gateway SHALL ship the **real WebSocket transport**: the `?token`+origin handshake (via the existing
`daemonUrlFromLocation`), connect, the **multi-`(project, topic)` subscription manager** (ref-counted across
panes, demultiplexing interleaved deltas by `(project, topic)`; an `Unsubscribe` is emitted when a pair's
ref-count reaches zero), reconnect with re-`Subscribe{from: lastSeq}`, and **`Resync` handling** (the deployed
per-`(project,topic)` lag signal). It SHALL perform client-side **`Seq` gap-detection** (expect `seq ===
last+1` per pair; on a jump, re-`Subscribe{from: last}`). Resume policy: **resume from the in-memory cursor
across a transient socket drop; cold-load a fresh Snapshot on page reload** (no client-side cursor persistence
— the daemon Snapshot is authoritative). **The gateway owns query issuance** for the seed: on subscribe it
SHALL send the appropriate `ClientMessage::Query` and correlate the `QueryResult` by `id` to seed the fold
(query-issuance is a gateway concern, not a hook concern — the hook consumes the folded observable).

#### Scenario: A dropped Fleet delta is detected and recovered
- **WHEN** a Fleet `Seq` jump (or a `Resync`) is observed for a `(project, topic)`
- **THEN** the gateway re-`Subscribe`s from the last cursor and replays the missed deltas — the gap is never
  silently absorbed

#### Scenario: The gateway issues the seed query
- **WHEN** a surface subscribes to a `(project, topic)` that needs a cold seed
- **THEN** the gateway sends the matching `Query`, correlates its `QueryResult` by `id`, seeds the projection,
  then folds subsequent deltas onto it — the hook never issues raw protocol queries

### Requirement: Standing point-queries are ref-counted, reconnect-refreshed, and evicted on disposal

Beyond the topic cold-seed, the gateway SHALL own **standing point-query** issuance for the non-topic reads a
surface needs (`Goals` / `GoalHistory` / `Cost` / `Beads` / `Roster` — point reads, not streaming pairs). A
standing query SHALL be **ref-counted by `Query.id`** (many consumers, one issuance; the hook owns the id
convention), **sent immediately when connected**, and **re-issued on reconnect** (in `onOpen`, alongside the
topic re-subscribes) so its result refreshes after a transient resume — **none dropped**, however many are
registered (the per-goal fan-out at N goals re-issues all 3N on reconnect). A standing query is **not a session
cache**: on the **last** disposal the gateway SHALL **evict the cached `queryResults[id]` slot**, so a
disposed-then-re-subscribed consumer reads a **fresh** result, never a stale value from before its own query
lands. The `subscribeTopic` seam carries **no generic `seed` parameter** (the topic cold-seed is the gateway's
own `RecentActivity` issuance; point reads are this standing-query path) — there is no dead-but-armed seed knob.

#### Scenario: A disposed query slot is evicted, not read stale
- **WHEN** the last consumer of a standing `Query.id` disposes, then a new consumer re-subscribes the same id
- **THEN** the cached slot is evicted on disposal and the re-subscribe reads empty until its fresh `QueryResult`
  lands — never the previous (stale) value

#### Scenario: Every standing query survives a reconnect
- **WHEN** N standing point-queries are registered and the socket drops then reconnects
- **THEN** all N are re-issued on the resumed socket (none dropped), so the surface's data refreshes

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

### Requirement: A framework-agnostic observable output; the Fantastical relabel map
The gateway SHALL expose its folded projection + War-Log + connection state as a **framework-agnostic
observable** (`subscribe(listener) → unsubscribe` + `getSnapshot()`; the `useSyncExternalStore` shape, **zero
React import**). It SHALL export a **typed connection-status union** (e.g. `Connecting | Connected |
Reconnecting | Disconnected`) — the headless half of the daemon-disconnected degraded-shell state (R9; the
`--color-shell-degraded`/`--color-seam-reconnect` tokens reserved in change 1 bind to it in change 4). This
replaces the ad-hoc `ConnectionStatus` string in the deleted `ws-client.ts` — there must be no untyped
connection state left behind. It SHALL NOT import `@tanstack/*` or any React cache — those enter only in the change-3 hooks
layer that adapts this observable. It SHALL host the **Fantastical relabel map** (the gateway side of the
indirection: a `Record<ChromeTerm, ChromeLabel>` with the **Standard** labels now; full Fantastical strings are
Phase 8). The Phase-0 `ws-client.ts`/`useDaemon.ts` are **deleted** (direct cutover) and replaced by this
gateway; the walking-skeleton view is re-pointed at it so its e2e stays green over the real transport.

#### Scenario: The gateway is consumable without React
- **WHEN** a node-level test (no React, no Chromium) subscribes to the gateway against the real daemon
- **THEN** it receives folded projection snapshots — proving the gateway is headless and the change-3 hooks can
  adapt it via `useSyncExternalStore`/`setQueryData`

#### Scenario: The walking-skeleton e2e survives the transport cutover
- **WHEN** `ws-client.ts`/`useDaemon.ts` are deleted and the walking-skeleton view is re-pointed at the gateway
- **THEN** the walking-skeleton e2e still passes (AgentOutput renders) — now proving the real gateway transport,
  with no second transport implementation left behind

