# Tasks — add-project-surface (Project §13 + the BF-3 War-Log cold-seed)

The BF-3 gateway fold is the highest-risk item and lands FIRST (table-tested at the pure-fold layer before any
view consumes it). Then domain selectors → hooks → Storybook-first molecules → surface wiring → gates.
Props-only `view/`; derivation in `domain/`+`hooks/`; no fifth layer; no new wire, no new deps. Classicist
tests (real `fake-agent` daemon at the node level + both-viewport Playwright; `wait_until`, no sleeps).

## 1. BF-3 War-Log cold-seed (gateway — MODIFY frontend-gateway, lands first)

- [x] 1.1 Gateway issues the seed: on a `(project, Fleet)` subscribe, send `Query{RecentActivity{project,
  limit}}` and correlate its `QueryResult` by `id` (`app/src/gateway/gateway.ts` — the `subscribeTopic`/seed
  path). Pick `limit` (e.g. 30, matching the dock's visible bound).
- [x] 1.2 Make the War-Log append **idempotent + order-preserving** (the real mechanism — `appendWarLog`
  currently blind-appends with no dedup, and the cold seed is a `seedQuery` arm that never reaches `foldDelta`'s
  forward cursor): in `war-log.ts`, give `WarLogProjection` a `(topic, seq)` membership check (a Set / last-seq
  map) and **merge-insert by `seq`** instead of blind append+slice. The cold seed is a backfill of OLDER
  entries (below the live head) — it MUST NOT ride `foldDelta`'s `seq <= cursor → no-op` (that would discard
  every backfilled row). The live append path adopts the same `(topic, seq)` idempotence.
- [x] 1.3 In `fold.ts` `seedQuery`, handle the `RecentActivity` arm — map each `ActivityRow{topic,seq,event,
  caused_by}` → the shared `WarLogEntry` shape and fold via the idempotent merge-insert append (1.2). Dedup key
  = the per-`(project,Fleet)` `seq` (NOT `log_seq`).
- [x] 1.4 Table-test the fold (pure, zero I/O): cold seed alone seeds the ring; **live-delta-before-cold-seed**
  → seed merge-inserts in oldest→newest order (no inversion); cold seed + overlapping live delta (either order)
  → exactly one entry; cold + non-overlapping live → both, ordered; `caused_by` preserved; no dropped live
  seam. Plus a node-level test vs the real `fake-agent` daemon that the cold dock renders the seeded tail (not
  "No recent activity yet").

## 2. Domain selectors (pure, extend queries.ts)

- [x] 2.1 In `app/src/domain/queries.ts` (pure, wire-types only, no React; table-test each): over
  `queryResults` — `projectViewFrom(results, id)`, `goalsFrom(results, project)`, `goalHistoryFrom(results,
  project)`, and **`goalStatusFrom(goal, conditions)`** (the goal colored-state mapping over
  `phase`/`review_round`/`withheld_gate` + open conditions → Building/"Reviewing·R{n}"/Blocked/Paused/… —
  M2; **escalate as a BF any state with no goal-owned source**, do not invent). Over the folded
  `WarLogProjection` (NOT `queryResults`) — **`goalActivityFrom(warLog, goal)`** (the GoalCard feed, via the
  deployed `warLogRowLabel`; M1). Do NOT add a `recentActivityFrom` over `queryResults` (it would read the
  un-folded seed).

## 3. Hooks (thin view-models)

- [x] 3.1 `useProject(id)` (header VM: name/posture/path/cost-pill), `useGoals(project)` (the bento VM — per
  card composes `goalStatusFrom`, `goalActivityFrom(warLog, goal)` for the feed, and the per-goal footer
  figures via per-goal `Beads{goal}`/`Roster{goal}`/`Cost{Goal}` seeds + `created_at` for age — M3, a
  within-project per-goal fan-out), `useGoalHistory(project)` (table VM), `useCost(scope)` (the §27 cost pill —
  wraps `costFigureFor`; reused by Goal/Hub later) in `app/src/hooks/`. Each = `useProjection(selector)` (+
  `useTopic(...,"Fleet",seed)` where it owns the subscription). Ensure selector referential stability
  (structural `isEqual`/memoized) so an unrelated Fleet delta doesn't re-render the whole bento.

## 4. Props-only molecules (Storybook-first: build → VR + axe → then wire)

- [x] 4.1 `PhaseProgressUnderline` (`view/components/PhaseProgressUnderline.tsx`) — 8 bars filled in the state
  color; props `{total, done, treatment}`. Story-matrix (0/partial/full done × states) + VR + axe. (A
  single-consumer `view/` molecule; promote to a primitive on the Goal screen's 2nd use — not change (1).)
- [x] 4.2 `ActivityFeed` (`view/components/ActivityFeed.tsx`) — mono left-rail multi-line; props = parsed feed
  rows {glyph, tone, text}; cold "No recent activity yet". Story-matrix (empty/mixed glyphs) + VR + axe.
- [x] 4.3 `GoalCard` (`view/components/GoalCard.tsx`) — dot + branch + state label + `PhaseProgressUnderline`
  + embedded `ActivityFeed` + footer; **blocked** (red edge) / **paused** (recede) / **empty** variants;
  props-only VM. Story-matrix (all variants) + VR + axe.
- [x] 4.4 `GoalHistoryTable` (`view/components/GoalHistoryTable.tsx`) — built on the change-(1) `Table`; cols
  Type · Goal · Result(merged·PR# / abandoned muted) · Cost · When; empty state. Story-matrix + VR + axe.
- [x] 4.5 `CostRollupPill` (`view/components/CostRollupPill.tsx`) — on `Meter`/`costFigureLabel`; Known /
  Estimated / **Unavailable ("cost unavailable", never $0)**. Story-matrix (all 3 availability arms) + VR + axe.

## 5. The Project surface (route main — direct cutover)

- [x] 5.1 Replace the `ProjectMain` placeholder (`app/src/routes/mains.tsx`) with the real §13 surface — one
  hook VM, two presentational shells (desktop / mobile via `useViewport`); header (name/subline/posture/
  `CostRollupPill`/`+New-goal` affordance — the affordance renders; its modal is change (4)); the goals bento
  (`GoalCard`s from `useGoals`); the Goal-History table (desktop only, §29.9); the OrchestratorSurface dock
  (reused, now seeded by §1). The placeholder is deleted, not annotated.
- [x] 5.2 Acceptance states: empty (no goals), loading (skeleton), error (region boundary), reconnect/degraded
  (the deployed R9 machinery consumed, not re-abstracted) — at both viewports.

## 6. Gates + close-out

- [x] 6.1 **§28 / no-client-aggregation gate (a unit test, not a grep — grep false-positives on legit per-run
  `Stalled` rendering):** a test asserting that a stalled run on this surface lights **no project-level
  "stalled" figure** (run state is rendered per-run/goal at its native altitude only; no `domain/`/`hooks/`
  reduce/count/filter-length over `RunState` produces a project/workspace stalled count).
- [x] 6.2 **No-new-wire split gate:** assert `add-project-surface` introduces no new `QueryKind`/
  `QueryResultKind` variant (Project §13 is served by the deployed queries; the Hub's `WorkspaceRollup` is
  BF-8/change (10), not here).
- [x] 6.3 dep-cruiser clean (props-only `view/`; `view ⊀ domain-values` with stories excluded; gateway sole
  `@orc/protocol` importer); `tsc --noEmit`; `pnpm -r lint`; `pnpm -r build`; the Storybook VR + axe matrix
  green per new molecule; the BF-3 fold table-tests + the node-level real-daemon test green; both-viewport
  Playwright (Project surface + the cold-seeded dock) vs `fake-agent` green; `no-v1-survivors` green.
- [x] 6.4 `openspec validate add-project-surface --strict`.
- [x] 6.5 Update `v2-specs/_planning/phase-5-surfaces-plan.md` Status: change (2) `add-project-surface`
  delivered; next = (3) `add-inbox-surface`.
- [x] 6.6 Archive: `openspec archive add-project-surface --yes`.
