## Context

Phase-4 change (2): the headless pure-TS half — Domain (total functions over wire enums) + the anti-corruption
gateway (WS transport + Snapshot/Delta fold + relabel). ZERO React. Sits on change-1's tokens + four-layer
dep-cruiser skeleton; consumed by change-3 hooks/primitives. A 4-member board (architect · frontend/design-
systems · AI-eng · Fowler) deliberated; this records the converged decisions.

## Decisions (board-resolved)

- **F1 — Gateway output: framework-agnostic observable; NO TanStack/Zustand in change (2) (unanimous; the
  highest-rework-risk seam).** The gateway exposes a plain `subscribe(listener)→unsubscribe` + `getSnapshot()`
  (the `useSyncExternalStore` shape, zero React) over the folded per-`(project,topic)` projection + War-Log +
  connection/`Resync` events. TanStack Query (durable Fleet cache) + Zustand (ephemeral AgentStream ring) are
  **change-3 hooks** that *adapt* this observable via `setQueryData`/`useSyncExternalStore`. Do not bake a
  React cache into a headless layer (un-testable at node level, layer violation); do not over-engineer a
  bespoke reactive-store framework either (a typed callback registry suffices). **Pinned:** gateway = headless
  observable out; TanStack enters only in change-3 hooks.
- **F2 — Real transport, two-tier test (unanimous).** Ship the real WS transport (`?token`+origin via the
  existing `daemonUrlFromLocation`, connect, reconnect re-`Subscribe{from:lastSeq}`, `Resync` handling). Test
  in two tiers: **(1)** the fold + `Seq` gap-detection + `Resync` reducer is a **pure function over synthetic
  frames** (deterministic unit bulk — gap, out-of-order, duplicate, Resync-mid-stream, ephemeral-reconnect-
  seam, `caused_by` pass-through); **(2)** the real-socket transport (handshake/reconnect/resume) tested at
  the **node level against the real `fake-agent` daemon** (no Chromium — that's change-4/R10; `wait_until` on
  observable state, no sleeps). A `Transport` interface seam keeps the reducer pure; the real WS impl ships +
  is tested against the real daemon (not a mocked collaborator).
- **F6 — Domain-map ↔ token seam: `satisfies Record<Enum, Treatment>` returning role-token identifiers
  (converged).** Two guarantees, two mechanisms: **(A) exhaustive over the enum** — `satisfies Record<Enum,
  Treatment>` over the generated wire enum makes a new variant a compile error in Domain (R6). **(B) the token
  exists** — `Treatment` ⊆ a **generated `ColorRole` union extracted from `styles.css` `@theme`** (parse
  `--color-*` role names) + a **drift gate** (the frontend analogue of the wire drift gate; `styles.css` is the
  token SoT). Maps return the **precise role-token name** (the full ~21-role set), **NOT** the lossy 4-tone
  cva key (which collapses Stalled/Blocked/Dead → one "danger" — insufficient for dots/borders/text). Maps live
  in `domain/` and return role names (not Tailwind class strings) → the anti-slop lint never sees a raw class
  in Domain, no exemption needed. **The `domain ⊀ view` boundary holds** because the shared vocabulary is the
  `@theme` token set (both layers point at it), not a TS module: View (change 3) resolves a `Treatment` →
  utility classes, and the 4-tone `ChipTone` bucketing for the tinted-chip *fill* stays a View concern
  (`treatmentToTone(Treatment): ChipTone`). Strategy = a lookup keyed on the discriminant, NOT a class
  hierarchy; no treatment DSL (Fowler — YAGNI).
- **F3 — ComposerState + DockSource as Domain total functions (converged).** `ComposerState` arms:
  `OrchestratorDirective` (Hub/Project — no agent, no free-text send — R2), `WorkerLive{queue, stop:Halt}`,
  `WorkerIdle{send}`, `AwaitingText` (Question → free-text `SendPrompt`), `AwaitingChoice{answers}`
  (Permission/Menu → typed `AnswerPrompt{PromptAnswer}`, never free text), `Stalled{respawning, Halt}`,
  `Dead{relaunch}`. `composerStateFor(runState, awaitingKind?, role, runPresent)` is total + `never`-defaulted
  on **both** `RunState` and `AwaitingKind`. **SendPrompt-vs-AnswerPrompt split:** Working/Idle/Question →
  `SendPrompt{text}`; Permission→`Approve|Deny`, Menu→`Choice{index}` via `AnswerPrompt`; **`Unknown` await →
  `AwaitingText`** (safe superset — never synthesize a menu). `Halt` is the Live→Stopped edge (WorkerLive/
  Stalled); **"You · took over" is a derived View tag** (human turn while `runState !== Working`), not a
  composer arm. `DockSource = AgentRun{run, runState, awaiting, stream} | OrchestratorSurface{warLog,
  affordances, inbox}`; `dockSourceFor(entity, roster)` yields `AgentRun` **iff** an inhabiting run's role ∈
  {Captain, Engineer, Reviewer, Scout, ConflictResolver, BoardMember} — `RootOrc`/`ProjectOrc` are **defensively
  excluded** (they exist in the enum but are never launched; never synthesize a fake transcript). Hub
  (Workspace) + Project → `OrchestratorSurface`; Goal → its Captain; Bead → its assignee.
- **AwaitingKind fold (G2 — a real gateway deliverable).** `AwaitingKind` is **NOT** on `RunState`/`RosterEntry`;
  it arrives via the `AgentAwaitingInput` event (AgentStream topic). The gateway SHALL fold the latest
  `AwaitingKind` per run into the `AgentRun` source, or `AwaitingChoice` is unreachable. `Awaiting` with
  `awaiting === null` (a gap before the kind lands) → `AwaitingText` (G1, safe default). If folding proves
  insufficient (dock opened before stream subscription), **escalate a wire addition** — do not guess the kind.
- **Orchestrator "stopped" (§10) belongs to the Captain, not Hub/Project (G3).** The §10 "orchestrator
  presented-and-awaits-you → Send" semantics apply to the **Captain** (`goal.run`, an `AgentRun`, whose
  `RunState` drives the composer). Hub/Project have no run → `OrchestratorDirective`. A Captain presenting a
  plan is carried by the goal's `withheld_gate` + open `Condition`, surfaced as a gate-`Approve` affordance
  **alongside** the composer — not a composer arm.
- **War-Log shape (R9).** `WarLogEntry{ seq, event: EventKind, entity: EntityRef|null (extracted per-EventKind
  arm — a total fn, `never`-default), causedBy: CorrelationId|null }`; `WarLogProjection{ entries (bounded
  ring), byCorrelation: Map }`. `caused_by` is **provenance** (grouping a command's fan-out), NOT a read-your-
  writes contract — read-your-writes is the synchronous `CommandResult`. The OrchestratorSurface dock
  client-folds Fleet (no history query; the cold-load cost is homed to Phase 8).
- **inboxSeverity.** Total over the 10 `ConditionKind`; NeedsYou = {PlanReview, Question, Blocked, GoalReview,
  Delivery, Escalation-when-cause≠Budget}, FYI = {BudgetAlert, Capacity, PlanInvalidated, Escalation-when-
  cause=Budget}, Ack = {GoalComplete}. **Branch on `cause` for the Escalation arm.** It is the *presentation*
  enrichment and SHALL agree with the authoritative `InboxEntry.needs_you` (a mismatch is a drift bug —
  asserted).
- **F5 — ChromeLabel + Fantastical + the dep-cruiser rule.** `ChromeLabel` branded type → `domain` (pure type);
  the relabel map → `gateway` (presentation). The relabel map's domain is a closed `ChromeTerm` union (~5
  chrome nouns); machine-truth strings aren't `ChromeTerm` → can't enter (compile error). Standard values now;
  full Fantastical strings = Phase 8. The protocol barrel is `export type *` (no value exports — `CONDITION_CAUSES`
  etc. live only in Rust); change (2) imports protocol **types** only, so the `gateway`-sole-value-importer
  dep-cruiser rule stays **armed + fixture-proven** (no value manufactured to light it). Domain importing wire
  *types* stays legal (the existing `type-only` dep-cruiser carve-out).
- **Walking-skeleton cutover (Fowler — decisive).** `ws-client.ts` + `useDaemon.ts` are **deleted** in change
  (2) (no compat shim — direct-cutover mandate; coexisting transports = the dual-write anti-pattern). The
  walking-skeleton e2e stays green by **re-pointing its view** (`App.tsx`/`StreamedPane.tsx`, a ~minimal
  surface) at the gateway — the assertion is still "AgentOutput renders," now over the real fold. That throwaway
  view is replaced by real hooks/shell in changes 3–4 (itself a clean cutover).
- **Two specs (architect):** `frontend-domain` (pure logic; the Domain/`satisfies`/derivations/brands) +
  `frontend-gateway` (the anti-corruption I/O boundary). Kept separate because the Domain↔gateway seam is the
  layer boundary the architecture turns on, with distinct testability contracts (pure unit vs real-daemon
  integration).

## Scope additions the board required (the change is incomplete without these)

Per AI-eng, a "domain + gateway" change that stops at ComposerState/DockSource/WarLog/inboxSeverity under-
delivers. These pure-TS derivations are IN scope: **roster derivation** (run↔EntityRef; the bead-card
merge-state = `MergeState` + a live ConflictResolver `RosterEntry` join), the **reach-mode target** (§9 Native
vs Reach; `dockSourceFor(reachTarget ?? native)`), the **lifecycle-rail node-state** (`railNodeStates(rail,
currentPhase)` → done|active|pending — data-driven, never hard-coded 8), **`statusToChip`** (round-bearing),
the **command-outcome treatment + idempotency-key rule** (fresh ULID per intent), **`needsYouCount`** rollup,
and the **cost-honesty** mapping.

## YAGNI cuts / what's deferred (homed)

- TanStack Query / Zustand / React hooks + all components/primitives/Storybook → **change 3**.
- The DTO-remapper (forbidden, not deferred — structurally blocked by the dep-cruiser type-only rule).
- Optimistic-update reconciliation engine → not built (caused_by is provenance; read-your-writes = synchronous
  `CommandResult`). The gateway surfaces `CommandResult` + folds the eventual Delta; no speculative `setQueryData`.
- ANSI/alt-screen parse + the stream-render primitive → **change 3** (gateway models the two topics + the
  bounded ring now; the vt-parser dep is priced into change-3's perf budget).
- A treatment DSL / theme-resolution engine → never (the map is a lookup).
- Full Fantastical strings + light theme → **Phase 8**.

## Audit revisions (applied after scaffolding)

An adversarial audit verified the wire grounding is essentially flawless (notably the load-bearing G2 premise —
`RosterEntry` does NOT carry `AwaitingKind`, forcing the gateway fold — is confirmed true) and applied five
seam-specification fixes: **(1)** the gateway exports a **typed connection-status union** (`Connecting|
Connected|Reconnecting|Disconnected`) — deleting `ws-client.ts` removed the only `ConnectionStatus` type; this
is the headless half of the R9 degraded shell. **(2)** **Query-issuance is a gateway concern** — the gateway
sends the seed `Query` and correlates `QueryResult` by `id` (the "seed from QueryResult" wording didn't say
who issues it). **(3)** `dockSourceFor` (gateway-free Domain) returns **identity + runState only**; the gateway
hydrates `awaiting`/`stream` — the `AgentRun` shape is the composed result, not the pure fn's return.
**(4)** exhaustiveness wording tightened: `satisfies Record<Enum,_>` for bare string-unions; exhaustive
`switch`+`never` for discriminated unions (`CommandOutcome`, `DomainStatus`); explicit `null` handling for
`ConditionCause|null`. **(5)** replace the loose `ColorToken` template type (change-1 stub) with the generated
`ColorRole` union, and correct the stale `.dependency-cruiser.cjs` comment (the gateway-protocol rule stays
dormant-but-correct, it does NOT activate in change 2). Confirmed both deltas are correctly ADD-only (the
walking-skeleton spec is behavioral; no MODIFIED needed).

## Risks

- **The gateway↔hook output seam** (Fowler's highest-rework-risk). *Mitigation:* pinned as headless-observable;
  TanStack only in change-3 hooks; the contract is recorded so 3–4 are additive.
- **Time-dependent transport tests.** *Mitigation:* the reducer is pure (synthetic frames); the real-socket
  test uses `wait_until` against the real `fake-agent` daemon, no sleeps.
- **`AwaitingKind` fold (G2).** *Mitigation:* fold from `AgentAwaitingInput`; the `Unknown`/`null`→AwaitingText
  safe default; escalate a wire addition only if folding is proven insufficient.
