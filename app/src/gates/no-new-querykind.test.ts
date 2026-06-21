// The no-new-wire split gate (task 6.2): `add-project-surface` is served entirely by
// the DEPLOYED query surface — it introduces NO new `QueryKind`/`QueryResultKind`
// variant (the Hub's cross-project `WorkspaceRollup` is BF-8 / change (10), not here).
//
// The pins below are `satisfies Record<Tag, true>`: a NEW wire variant adds a union
// member, which makes the record non-exhaustive → a COMPILE error here. So this gate
// fails the build the moment a variant is added, without runtime introspection of a type.

import type { QueryResultTag, QueryTag } from "@orc/protocol";
import { describe, expect, it } from "vitest";

const DEPLOYED_QUERY_TAGS = {
  DaemonStatus: true,
  Projects: true,
  Inbox: true,
  Goals: true,
  Beads: true,
  Cost: true,
  Plan: true,
  Roster: true,
  Dependencies: true,
  GoalHistory: true,
  ConditionHistory: true,
  ProjectConfig: true,
  RecentActivity: true,
} as const satisfies Record<QueryTag, true>;

const DEPLOYED_QUERY_RESULT_TAGS = {
  DaemonStatus: true,
  Projects: true,
  Inbox: true,
  Goals: true,
  Beads: true,
  Cost: true,
  Plan: true,
  Roster: true,
  Dependencies: true,
  GoalHistory: true,
  ConditionHistory: true,
  ProjectConfig: true,
  RecentActivity: true,
} as const satisfies Record<QueryResultTag, true>;

describe("no-new-QueryKind split gate", () => {
  it("the wire query surface has not grown", () => {
    // If you see this fail (here or as a compile error on the records above), the wire
    // surface grew. Was that intentional — and does the new variant belong to THIS change,
    // or to a backend predecessor (e.g. the Hub's `WorkspaceRollup`, BF-8 / change (10))?
    expect(Object.keys(DEPLOYED_QUERY_TAGS)).toHaveLength(13);
    expect(Object.keys(DEPLOYED_QUERY_RESULT_TAGS)).toHaveLength(13);
  });
});
