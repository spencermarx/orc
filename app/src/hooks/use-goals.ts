// `useGoals(project)` — the Active & Paused Goals bento view-model, as a discriminated
// surface-state union (SF-2: the surface owns its loading / disconnected / degraded /
// empty / ready acceptance states, rather than rendering "Loading project…" forever when
// the daemon is gone). It owns the `(project, Fleet)` subscription (live deltas + the
// BF-3 `RecentActivity` cold seed the gateway auto-issues), and issues the project-level
// `Goals` + `Inbox` queries (the inbox is issued ONCE here; each card READS its slot).
//
// The per-goal data is NOT assembled here: the route renders a `<GoalCardContainer>` per
// goal, each driving `useGoalCard` over its own slot references (SF-1) — so this hook
// returns the goal LIST, not `GoalCardVM[]`. §28: it performs no cross-project aggregation
// and no client-derived "stalled" rollup.

import { useMemo } from "react";

import type { Condition, GoalView } from "@orc/protocol";
import { goalsFromSlot, goalsQueryId, inboxFromSlot, inboxQueryId } from "../domain";
import { useConnection } from "./use-connection";
import { useQuery } from "./use-query";
import { useSlot } from "./use-slot";
import { useTopic } from "./use-topic";

const FLEET = { topic: "Fleet" } as const;

/**
 * The Project §13 surface state — the **data** acceptance-gating states, owned by the
 * surface (loading / empty / ready) plus the connection-derived `disconnected` and the
 * `reconnecting` degraded flag.
 *
 * There is deliberately **no `error` arm** (N-1): a `Goals{project}` query carries no
 * in-band error (`QueryResultKind` has no error variant), and a protocol `WireError`
 * (`Unauthorized`/`UnknownTopic`/`BadRequest`) is a GLOBAL connection signal, not
 * per-Project data — so it is surfaced ONCE at the connection layer (the R9 toast via
 * `useProtocolErrorToasts`), inherited by every surface, never duplicated as a per-surface
 * state. The spec records protocol-error as connection/R9-owned; see ADR-026.
 */
export type ProjectSurfaceState =
  | { kind: "disconnected" }
  | { kind: "loading"; reconnecting: boolean }
  | { kind: "empty"; reconnecting: boolean }
  | {
      kind: "ready";
      goals: readonly GoalView[];
      /** The project's open conditions — derived ONCE here (one `.map`, not N — S2-5), each card filters its own goal. */
      conditions: readonly Condition[];
      reconnecting: boolean;
    };

export function useGoals(project: string): ProjectSurfaceState {
  // Live Fleet deltas + the BF-3 RecentActivity cold seed (gateway auto-issues it).
  useTopic(project, FLEET);
  // The bento data: the project's goals + its open conditions (Inbox issued ONCE here).
  // S2-6 (forward-looking): `Inbox{project}` is issued here for the per-card conditions; its
  // `needs_you` count has no project-header consumer yet. When Phase-5 (3) `add-inbox-surface`
  // lands, confirm whether issuance stays here or moves to a dedicated `useInbox(project)`
  // the Hub also reuses — a single owner, not two issuers of the same slot.
  useQuery({ id: goalsQueryId(project), kind: { query: "Goals", project } });
  useQuery({ id: inboxQueryId(project), kind: { query: "Inbox", project } });

  const connection = useConnection();
  const goalsSlot = useSlot(goalsQueryId(project));
  const goals = goalsFromSlot(goalsSlot);

  // The project's open conditions, mapped ONCE per inbox tick (the slot is a stable ref),
  // passed down to every card — not re-mapped N times across the bento (S2-5). This is also
  // the natural seam for a future project-header `needsYou` consumer (one shared derivation).
  const inboxSlot = useSlot(inboxQueryId(project));
  const conditions = useMemo(() => inboxFromSlot(inboxSlot).items.map((i) => i.condition), [inboxSlot]);

  // `Reconnecting`/`Connecting` → data may be stale; surface a degraded marker but keep
  // showing the last-known content (never blank it).
  const reconnecting = connection === "Reconnecting" || connection === "Connecting";

  if (connection === "Disconnected") return { kind: "disconnected" };
  if (goalsSlot === undefined) return { kind: "loading", reconnecting };
  if (goals.length === 0) return { kind: "empty", reconnecting };
  return { kind: "ready", goals, conditions, reconnecting };
}
