# Design — Project (§13) surface + the War-Log cold-seed

Phase-5 change (2), the Project §13 read-only OrchestratorSurface monitoring surface + the BF-3 War-Log
cold-seed gateway wiring. Board-resolved 2026-06-20 (architect · backend eng · frontend lead · Fowler).

## The split (why Project ships now, Hub waits)

The board ruled (3-of-4 + the wire-owner, with Fowler decisive) that the Hub's cross-project metrics are a
**server-owned read model** (BF-8 → `WorkspaceRollup`): §28 forbids the client deriving "Stalled" (run-health
`RunState::Stalled` ≠ the orchestrator project-stall signal), the deployed read-projections invariant requires
every UI datum to have a single cold-query source + a live-delta source (an N-fan-out sum has neither), and
Shipped/Spend/footers carry windowed/comparative figures the flat per-project queries can't express. The lone
dissent (client fan-out) collapsed on its own terms — it conceded Stalled must be server-owned but claimed a
server count exists, which it does not. **Project §13, by contrast, is per-project and fully served by the
deployed wire** — so it ships now, gap-free, and the Hub becomes `add-workspace-rollup` → `add-hub-surface`.
This is the BF-7→Settings precedent: escalate the gap, ship the gap-free half.

## The Project surface

A composed route main (replacing the `ProjectMain` placeholder, direct cutover) — **one `hooks/` view-model,
two props-only presentational shells** (desktop / mobile, selected by the deployed `useViewport`; the `Dock`
`variant` pattern). No fifth `features/` layer (P5-R7): the route main composes hooks + props-only `view/`
organisms.

**New props-only molecules** (Storybook-first, VR + axe, before wiring):
- **`GoalCard`** — status dot + branch (mono) + colored state label + the phase-progress-underline + an
  embedded `ActivityFeed` + a mono footer (`4 beads · 0 live · $5 · 2h`). Variants: **blocked** (red edge),
  **paused** (recede / idle dot), **empty**. Shares the deployed `.card` family with `BeadCard` but is its own
  component (different content).
- **`PhaseProgressUnderline`** — the 8-bar progress underline filled in the state color (distinct from the
  deployed 8-phase `LifecycleRail`). A new `view/` molecule, **single-consumer now**; promote to a shared
  primitive on the Goal screen's 2nd use (change 5), per R13/ADR-025 — **not** retrofitted into change (1)
  (its shape is being discovered against goal-card data; that's the per-consumer case, not the
  externally-pinned-control case).
- **`ActivityFeed`** — a mono left-rail multi-line feed with semantic glyphs (green `✓`/`›`, amber `!`/`?`,
  faint pending); cold copy "No recent activity yet" (matching the deployed dock's honest empty).
- **`GoalHistoryTable`** — built on the change-(1) `Table` primitive: Type · Goal · Result
  (`merged · PR#412` green / `abandoned` muted) · Cost · When. Desktop only (§29.9 mobile omits it).
- **`CostRollupPill`** — built on `Meter`/`costFigureLabel`: the neutral mono `24h $12 · 640k tok` rollup, the
  §27 availability union ("cost unavailable" muted, **never `$0`**).

**Reused as-is:** the OrchestratorSurface `Dock` (War-Log + Inbox + needs-you — now non-empty thanks to the
BF-3 seed below), `Dot`, the posture pill, the primary-action button, `Panel`, `Text`, `Surface`.

## The hooks + domain split (derivation out of the view)

- **`domain/` selectors** (pure, extend `queries.ts`): over `queryResults` — `projectViewFrom(results, id)`,
  `goalsFrom(results, project)`, `goalHistoryFrom(results, project)`; **`goalStatusFrom(goal, conditions)`** (see
  below); and — distinctly, over the **folded `WarLogProjection`** (NOT `queryResults`) —
  **`goalActivityFrom(warLog, goal)`** (the GoalCard's embedded feed). Total functions over wire enums; no React.
  - **M1 fix — the embedded activity feed reads the FOLDED War-Log, not a raw query slice.** A
    `recentActivityFrom(queryResults, …)` would read the *un-folded, un-deduped* `RecentActivity` seed — the
    exact raw data the BF-3 fold exists to absorb. Instead the GoalCard feed is `goalActivityFrom(warLog, goal)`:
    a selector over the **folded `WarLogProjection`** (the same projection the dock reads via `useWarLog`),
    filtered to the goal + its beads, labeled via the deployed `warLogRowLabel` (DRY — one labeling path). Its
    sparseness when older events scroll past the bounded ring is an honest limitation (same as the dock).
  - **M2 fix — the goal "colored state" is a SPECIFIED, tested derivation, not a free read.** `DomainStatus`
    (Building/Reviewing/Blocked/Paused) rides `BeadView.status`, **not** `GoalView` — `GoalView` carries only
    `phase`/`review_round`/`withheld_gate`/`involve`. So the goal-level colored state is a pure
    `goalStatusFrom(goal, conditions)` over **goal-owned** fields (phase → Building/Investigate/Deliver/…;
    phase Review + `review_round` → "Reviewing · R{n}"; `withheld_gate`/an open `Blocked` condition → Blocked;
    paused → from the goal's autonomy/idle posture) — a goal's own lifecycle state is authoritative on its own
    `GoalView` + conditions (the single-goal case; NOT the §28 cross-project orchestrator-owned rollup, so it
    is legitimately client-derived). It is **table-tested** with the mapping pinned in a spec scenario. **Apply
    note:** the apply session SHALL confirm each colored-state value (esp. "Paused") has a goal-owned wire
    source; if one does not, **escalate it as a BF** rather than invent a heuristic (the §28 discipline).
- **`hooks/` view-models** (thin — `useProjection(selector)` + `useTopic`): `useProject(id)` (header VM),
  `useGoals(project)` (the bento VM — see the footer note), `useGoalHistory(project)` (table VM), `useCost(scope)`
  (the §27 cost pill — wraps `costFigureFor`; the missing `useCost`, reused by Goal/Hub later). The
  aggregation/derivation lives here + in `domain/`; **`view/` receives finished VMs as props**.
  - **M3 fix — the GoalCard footer's per-goal datums have explicit sources.** "N beads · M live · $X · age":
    bead count ← `Beads{goal}`; live count ← `Roster{goal}`/the per-project `Fleet` roster; "$X" ← `Cost{Goal}`
    (a `Cost{scope}` read via `useCost`); age ← `created_at`. These are **per-goal queries the bento issues per
    card** (bounded by the project's goal count — a within-project fan-out, NOT the §28 cross-project rollup
    smell; each reads an authoritative per-goal query, none re-derives an orchestrator-owned aggregate). The
    footer is pinned to exactly these sources in a scenario; nothing decorative implies an unwired path.

**§28 honesty (the discipline this surface keeps):** Project renders run/goal state at its **native
altitude** — a goal's state, a run's liveness from the per-project `Fleet` roster — and performs **no
cross-project aggregation** and **no client-derived "stalled" rollup**. Cost flows only through
`useCost`/`costFigureLabel` (which models `Unavailable`); a missing figure is never defaulted to `$0`, and a
stalled-looking run is never summed into a project "stalled" metric (that metric is the Hub's, server-owned,
BF-8). Encoded as a test: a stalled run does not light any project-level "stalled" figure on this surface.

## The BF-3 War-Log cold-seed (MODIFY frontend-gateway)

The deployed gateway issues cold queries on subscribe but does **not** yet issue `RecentActivity`; the War-Log
is delta-only (the dock shows "No recent activity yet" cold). This change adds the consumption wiring the
gateway spec already mandates ("the gateway owns query issuance for the seed"):

1. **Issue:** on a `(project, Fleet)` subscribe, the gateway sends `Query{RecentActivity{project, limit}}`
   alongside establishing the live subscription, correlating the `QueryResult` by `id` (`gateway.ts` seed path).
2. **Map to the shared entry shape:** each returned `ActivityRow{topic, seq, event, caused_by}` maps to the
   **same `WarLogEntry` shape** the live path produces (`ActivityRow` mirrors `Delta` minus the redundant
   project) — one entry shape, one projection structure (the View reads the unified War-Log via the deployed
   `useWarLog`, agnostic to entry origin).
3. **Backfill via an idempotent, order-preserving append (the real mechanism — corrects the naive design).**
   The deployed reducer has **no War-Log dedup**: `appendWarLog` blindly `[...entries, e].slice(-cap)`, and the
   only dedup that exists is the **forward cursor** check inside `foldDelta` (`seq <= cursor → no-op`), which
   the cold seed never reaches (it is a `seedQuery` arm, disjoint from `foldDelta`). Crucially the cold seed is
   a **backfill of OLDER entries** (the recent tail, `seq` below the live head/cursor) — so it **must not** be
   routed through `foldDelta`'s forward cursor (that would no-op every backfilled row). Therefore this change
   makes the War-Log append **idempotent + order-preserving**: `WarLogProjection` gains a `(topic, seq)`
   membership check (a `Set`/last-seq map) so a seed row already present from the live stream (or a prior seed)
   is skipped, and seeded rows are **merge-inserted by `seq`** (not blind-appended) so a cold seed arriving
   **after** live deltas (the gateway issues `Subscribe` + `Query` concurrently — live can land first) cannot
   invert the oldest→newest order. Dedup key = the per-`(project, Fleet)` `seq` (NOT the internal `log_seq`).
   The live `appendWarLog` path adopts the same `(topic, seq)` idempotence so live↔seed overlap collapses
   either arrival order.

This is the single highest-risk item and is **gateway-layer — it lands first**, table-tested at the pure-fold
layer (cold seed alone; **live-delta-before-cold-seed** ordering; cold/live overlap → exactly one entry; no
dropped live seam; oldest→newest preserved) before any view consumes it. It is a MODIFY to `frontend-gateway`
(the backend half is already closed; this is consumption). The same seam is what the Hub's dock reuses later.

## Risks

1. **The BF-3 fold dedup (highest).** A bug double-renders activity or drops the live seam, in the shared
   reducer feeding every OrchestratorSurface dock. Mitigation: table-test the fold (zero I/O) for
   cold/live overlap + ordering before UI consumption; it is the literal acceptance gate.
2. **Selector referential stability across the bento.** `goalsFrom`/`goalHistoryFrom` allocate fresh objects;
   without structural `isEqual`/memoization an unrelated Fleet delta re-renders the whole bento. Mitigation:
   pure selectors + per-card `isEqual`, tested for stability (not discovered in a profiler).
3. **§27/§28 honesty leaking into the view under deadline** (defaulting cost to `$0`, inferring stalled).
   Mitigation: cost only via `useCost`/`costFigureLabel`; the no-client-stalled-aggregation test gate.
