// `useInbox()` — the inbox view-model: the seeded `Inbox` items + the authoritative
// "Needs you" count. Delegates to the pure `inboxFrom` selector; the per-row severity
// + glyph rendering is the `InboxRow` view primitive's, wired by the Phase-5 surface.

import { useMemo } from "react";

import type { InboxEntry } from "@orc/protocol";
import { inboxFrom } from "../domain";
import type { GatewaySnapshot } from "../gateway";
import { useProjection } from "./use-projection";

export type InboxView = { items: readonly InboxEntry[]; needsYou: number };

const selectQueryResults = (s: GatewaySnapshot): GatewaySnapshot["queryResults"] => s.queryResults;

export function useInbox(): InboxView {
  const queryResults = useProjection(selectQueryResults);
  return useMemo(() => inboxFrom(queryResults), [queryResults]);
}
