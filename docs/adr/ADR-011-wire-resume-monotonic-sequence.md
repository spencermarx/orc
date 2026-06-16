# ADR-011: Wire reconnect/resume + per-topic monotonic sequence + projection versioning

- **Status:** Accepted (decided in Phase 0; the durable sequence + projection versioning landed in Phase 2)
- **Source of truth:** the [`wire-protocol`](../../openspec/specs/wire-protocol/spec.md) spec, with the
  durable total order + cursor in [`state-store`](../../openspec/specs/state-store/spec.md) and projection
  versioning in [`read-projections`](../../openspec/specs/read-projections/spec.md)
- **Supplements:** [high-level plan §5.4](../../v2-specs/_planning/orc-rewrite-high-level-plan.md)

## Context
The UI promises live truth and must survive reconnects without losing or duplicating deltas.

## Decision
Subscriptions deliver snapshot-then-delta ordered by a **per-topic monotonic sequence** that doubles
as the **resume cursor**; the wire is generated from the domain model via ts-rs and guarded by a drift
gate + round-trip + `never`-default tests.

## Realization (per-`(project, topic)` resume — `add-restart-and-resume-continuity`)
The sequence is **per-`(project, topic)`** end to end: `Subscribe`/`Snapshot`/`Delta`/`Unsubscribe`
carry a mandatory **`project` scope** (a subscription is one per pair, each with its own `from`), so a
multi-project client demuxes two projects' independent sequence spaces off each delta — the deployed
resume had satisfied only the hardcoded system project. Honored against the durable per-`(project,
topic)` cursor table, a reconnect (and a **daemon restart**) resumes every subscribed project's stream
with no gap or duplicate; the server's per-connection bookkeeping is keyed per pair (the single scalar
cursor is retired — direct cutover). The persisted `Seq` is `i64`, the wire `Seq` `u32`; the boundary
cast at the wire edge is a recorded v1 decision (4B deltas/pair). See the MODIFIED
[`wire-protocol`](../../openspec/specs/wire-protocol/spec.md) requirement "Subscriptions with monotonic
resume".

## Realization (Phase 4 — the lag signal + War-Log provenance — `add-ui-read-projections`)
Two additions close the deployed silent-drop gap and give the War Log attribution (see the MODIFIED
[`wire-protocol`](../../openspec/specs/wire-protocol/spec.md)):
- **`Resync{project, topic, from}` per `(project, topic)`:** a backpressure drop is no longer silent.
  The `Hub` lag flag is tracked **per pair** (not a lossy connection-wide bool that any successful send
  resets), recording the **pre-gap cursor** at the moment of the first drop; once the connection can
  write again it emits a `Resync` naming the exact dropped pair. Per-topic semantics: **`Fleet`**
  (durable) → the client re-`Subscribe`s from `from` and the daemon replays via the activity log;
  **`AgentStream`** (ephemeral, never persisted) → an honest "reconnected" seam, never a false-complete
  scrollback. This consumes the deployed-but-unread `Hub::is_lagged` signal; client-side `Seq`
  gap-detection stays a complementary backstop.
- **`Delta.caused_by` — War-Log provenance, not a reconciliation contract** (board D1): a distinct
  `CorrelationId` minted from `Command.id` at the cascade root (**not** the dedup `idempotency_key`,
  which a `Duplicate` redelivery shares), stamped on the `activity_log` row by the imperative-shell
  post-commit re-feed **under the connection lock** (never the pure fold, never inside the `EventKind`
  JSON — a sibling column, inert to replay → rebuild-equals-incremental holds) and echoed on the
  `Delta`. Read-your-writes stays the synchronous `CommandResult{Applied|Rejected|Duplicate}`, **not** a
  "wait for the full `caused_by` set" (no honest terminator). Autonomous/liveness/agent-output events
  carry `null`.

## Realization (Phase 4 change 2 — the client consumer — `add-frontend-domain-and-gateway`)
The frontend gateway is now the **client half** of this contract (see
[`frontend-gateway`](../../openspec/specs/frontend-gateway/spec.md)). A **pure fold reducer**
(`fold(state, ServerMessage) → {state, outbound}`) seeds from `QueryResult` and folds ordered
`Delta.event` per `(project, topic)` with client-side **`Seq` gap-detection** (a jump re-`Subscribe`s
from the last cursor as an `outbound` effect — the gap is never silently absorbed), handles
**`Resync`** per the topic's durability (**`Fleet`** re-`Subscribe`s and replays; **`AgentStream`** shows
the honest reconnected seam on its bounded ring), and projects `Delta.caused_by` into a **War-Log**
(provenance grouping by `CorrelationId`, **not** a read-your-writes contract — that stays the synchronous
`CommandResult`). The transport resumes from the **in-memory cursor** across a socket drop and cold-loads
on page reload (the daemon Snapshot is authoritative; no client cursor persistence). Proven two-tier: the
reducer over synthetic frames + the real socket against the real `fake-agent` daemon at node level
(forced drop → reconnect → resume).

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
