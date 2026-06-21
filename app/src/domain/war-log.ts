// The War-Log projection — a pure domain projection of folded **Fleet** events
// carrying their `caused_by` as **provenance** (grouping a command's imperative-shell
// fan-out), NOT a read-your-writes contract (that is the synchronous `CommandResult`).
// It lives in `domain/` because it is pure data over the closed wire enums (no React,
// no socket); the gateway's fold calls `mergeWarLog`, and the Project surface's
// `goalActivityFrom` selector reads the folded projection here (M1 — the goal feed
// reads the FOLDED, deduped War-Log, never a raw `RecentActivity` query slice).
//
// BF-3 (the cold seed): the live Fleet stream and the `RecentActivity` cold seed fold
// into this **one** projection through **one** entry shape (`ActivityRow` mirrors a
// `Delta` minus the redundant project). Because the cold seed is a backfill of OLDER
// entries (its `seq` is below the live head), the fold is a **merge-insert, not an
// append** (`mergeWarLog`): **idempotent + order-preserving** — a `(topic, seq)`
// membership set skips a row already present, and a row is **merge-inserted by `seq`**
// so a late cold seed of older rows cannot invert the oldest→newest order.

import type {
  BeadId,
  CorrelationId,
  EntityRef,
  EventKind,
  GoalId,
  Seq,
  Topic,
} from "@orc/protocol";

import type { Treatment } from "./treatments";
import { warLogRowLabel } from "./war-log-row";

// The War-Log ring bound + the BF-3 cold-seed limit live HERE (S2-4) — beside `mergeWarLog`
// and the `(topic,seq)` merge-insert they govern — because their relationship is a DOMAIN
// invariant (`WAR_LOG_SEED_LIMIT <= WAR_LOG_CAPACITY / 2`, pinned in `gates/war-log-bounds`):
// the cold seed's `(topic,seq)` idempotence only holds while the seeded tail fits inside the
// ring with headroom for a live burst. The gateway/fold import these, not vice-versa.

/** The bounded War-Log ring capacity (oldest entries dropped first). */
export const WAR_LOG_CAPACITY = 1000;

/** The BF-3 cold-seed bound — the recent War-Log tail to backfill (matches the dock's visible bound). */
export const WAR_LOG_SEED_LIMIT = 30;

export type WarLogEntry = {
  /** The per-`(project, Fleet)` sequence this entry rode (live `Delta.seq` / cold `ActivityRow.seq`). */
  seq: Seq;
  /** The topic it rode — the `(topic, seq)` dedup pair (Fleet for every War-Log event today). */
  topic: Topic;
  event: EventKind;
  /** The entity the event is about — per-`EventKind` extraction, `null` for run/daemon events. */
  entity: EntityRef | null;
  /** The command-cascade provenance correlation; `null` for autonomous/liveness/output events. */
  causedBy: CorrelationId | null;
};

export type WarLogProjection = {
  /** A bounded, oldest-dropped window of the most recent entries (a re-sliced readonly array, not a mutable ring), ordered oldest→newest by `seq`. */
  entries: readonly WarLogEntry[];
  /** Grouping by provenance correlation — a command's fan-out read in one place. */
  byCorrelation: ReadonlyMap<CorrelationId, readonly WarLogEntry[]>;
  /** `(topic, seq)` membership — the BF-3 idempotence guard for the cold-seed/live overlap. */
  keys: ReadonlySet<string>;
};

export const EMPTY_WAR_LOG: WarLogProjection = {
  entries: [],
  byCorrelation: new Map(),
  keys: new Set(),
};

/**
 * The `(topic, seq)` identity of a War-Log entry — the BF-3 dedup key. It is the
 * per-`(project, Fleet)` sequence the live `Delta`/cold `ActivityRow` carry, **NOT**
 * the internal `log_seq`.
 */
export function warLogKey(topic: Topic, seq: Seq): string {
  const t = topic.topic === "Fleet" ? "Fleet" : `AgentStream:${topic.run}`;
  return `${t} ${seq}`;
}

/** The subject entity of an event — total over the `EventKind` union (`never`-defaulted). */
export function entityForEvent(event: EventKind): EntityRef | null {
  switch (event.event) {
    // Run / daemon events carry a `RunId` or nothing — not an entity node.
    case "DaemonReady":
    case "AgentSpawned":
    case "AgentOutput":
    case "AgentRunStateChanged":
    case "AgentAwaitingInput":
    case "AgentRespawned":
    case "AgentReaped":
      return null;
    case "ProjectCreated":
    case "ProjectConfigResolved":
      return { entity: "Project", id: event.project };
    case "GoalCreated":
    case "GoalPhaseSet":
    case "PlanRevised":
      return { entity: "Goal", id: event.goal };
    case "BeadCreated":
    case "BeadDependencyAdded":
    case "BeadAssigned":
    case "BeadStatusSet":
      return { entity: "Bead", id: event.bead };
    case "ConditionEmitted":
    case "ConditionResolved":
    case "GateWithheld":
    case "GateReleased":
    case "ReviewVerdictReached":
      return event.on;
    case "CostUpdated":
      return event.scope;
    default: {
      const _never: never = event;
      return _never;
    }
  }
}

/**
 * Merge a Fleet event (live or cold-seeded) into the bounded War-Log ring. This is a
 * **merge-insert, not an append**: **idempotent** (a `(topic, seq)` already present is
 * skipped, collapsing a cold/live overlap to exactly one entry in either arrival order)
 * and **order-preserving** (the entry is inserted at its `seq` position, never blindly
 * at the end, so a late cold seed of older rows does not invert oldest→newest). The name
 * is deliberate — a reader must not assume this adds, nor that it adds at the tail.
 * Re-indexes provenance from the final ring.
 */
export function mergeWarLog(
  log: WarLogProjection,
  entry: WarLogEntry,
  capacity: number,
): WarLogProjection {
  if (log.keys.has(warLogKey(entry.topic, entry.seq))) return log;
  const entries = insertBySeq(log.entries, entry).slice(-capacity);
  return reindex(entries);
}

/** Insert `entry` keeping the ring ordered ascending by `seq` (a stable merge-insert). */
function insertBySeq(entries: readonly WarLogEntry[], entry: WarLogEntry): WarLogEntry[] {
  let i = entries.length;
  for (let j = 0; j < entries.length; j++) {
    if (entries[j]!.seq > entry.seq) {
      i = j;
      break;
    }
  }
  return [...entries.slice(0, i), entry, ...entries.slice(i)];
}

/** Rebuild the provenance index + `(topic, seq)` membership from the (post-slice) ring. */
function reindex(entries: readonly WarLogEntry[]): WarLogProjection {
  const byCorrelation = new Map<CorrelationId, WarLogEntry[]>();
  const keys = new Set<string>();
  for (const e of entries) {
    keys.add(warLogKey(e.topic, e.seq));
    if (e.causedBy === null) continue;
    const group = byCorrelation.get(e.causedBy);
    if (group) group.push(e);
    else byCorrelation.set(e.causedBy, [e]);
  }
  return { entries, byCorrelation, keys };
}

// ── The GoalCard's embedded activity feed (M1) ────────────────────────────────
// Sourced from the FOLDED War-Log filtered to the goal + its beads — the same
// projection the dock reads via `useWarLog`, never a raw `RecentActivity` slice.

/** A semantic feed glyph — the view maps it to a Lucide icon (anti-slop: no emoji). */
export type FeedGlyph = "done" | "progress" | "attention" | "pending";

/** One parsed activity-feed row — labelled via the deployed `warLogRowLabel` (DRY). */
export type GoalActivityRow = {
  id: string;
  text: string;
  treatment: Treatment;
  glyph: FeedGlyph;
};

/** The most-recent activity rows to show in a card's embedded feed. */
export const ACTIVITY_FEED_LIMIT = 6;

/**
 * The goal's embedded activity feed (M1): the folded War-Log entries whose subject is
 * the goal or one of its beads, newest-first and bounded, each labelled via the
 * deployed `warLogRowLabel`. Sparse when older events scroll past the bounded ring —
 * an honest limitation (the same as the dock), never a fabricated backfill.
 */
export function goalActivityFrom(
  warLog: WarLogProjection,
  goal: GoalId,
  beadIds: readonly BeadId[],
): GoalActivityRow[] {
  const beads = new Set<string>(beadIds);
  const matched = warLog.entries.filter((e) => entityMatchesGoal(e.entity, goal, beads));
  return matched
    .slice(-ACTIVITY_FEED_LIMIT)
    .reverse()
    .map((e) => {
      const { label, treatment } = warLogRowLabel(e.event);
      return { id: warLogKey(e.topic, e.seq), text: label, treatment, glyph: feedGlyphFor(treatment) };
    });
}

function entityMatchesGoal(
  entity: EntityRef | null,
  goal: GoalId,
  beads: ReadonlySet<string>,
): boolean {
  if (entity === null) return false;
  if (entity.entity === "Goal") return entity.id === goal;
  if (entity.entity === "Bead") return beads.has(entity.id);
  return false;
}

/** Bucket a row's treatment into a semantic feed glyph (presentation, total with default). */
function feedGlyphFor(treatment: Treatment): FeedGlyph {
  switch (treatment) {
    case "status-done":
    case "state-working":
    case "cost-known":
      return "done";
    case "cond-needs-you":
    case "status-blocked":
    case "state-stalled":
    case "state-dead":
      return "attention";
    case "ink-tertiary":
    case "state-idle":
      return "pending";
    default:
      return "progress";
  }
}
