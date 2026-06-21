// `useProject(id)` — the Project §13 header view-model: it issues the `Projects` query
// and reads the project's `ProjectView` (name / autonomy posture / repo path) back via
// the pure `projectFromSlot` narrower over the single `projects` slot (SF-1: a per-slice
// read, stable across unrelated query ticks). Returns `null` until the project is seeded.

import type { ProjectId, ProjectView } from "@orc/protocol";
import { projectFromSlot, projectsQueryId } from "../domain";
import { useQuery } from "./use-query";
import { useSlot } from "./use-slot";

export function useProject(id: ProjectId): ProjectView | null {
  useQuery({ id: projectsQueryId, kind: { query: "Projects" } });
  return projectFromSlot(useSlot(projectsQueryId), id);
}
