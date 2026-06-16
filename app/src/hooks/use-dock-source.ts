// `useDockSource(entity)` — which dock an entity drives (`AgentRun` iff an inhabiting
// run's role is conversational, else `OrchestratorSurface`). Reads the seeded roster
// off the snapshot's `queryResults` (a stable reference) and delegates to the pure
// `rosterFrom` + `dockSourceFor` derivations.

import { useMemo } from "react";

import type { EntityRef } from "@orc/protocol";
import { dockSourceFor, rosterFrom, type DockSource } from "../domain";
import type { GatewaySnapshot } from "../gateway";
import { useProjection } from "./use-projection";

const selectQueryResults = (s: GatewaySnapshot): GatewaySnapshot["queryResults"] => s.queryResults;

export function useDockSource(entity: EntityRef): DockSource {
  const queryResults = useProjection(selectQueryResults);
  const entityKey = `${entity.entity}:${entity.id}`;
  return useMemo(
    () => dockSourceFor(entity, rosterFrom(queryResults)),
    // `entity` is value-identified by `entityKey` (the object is re-created each render).
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [entityKey, queryResults],
  );
}
