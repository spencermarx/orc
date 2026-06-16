# Tasks — Frontend Domain layer + anti-corruption gateway (Phase-4 change 2)

Headless pure-TS; ZERO React components / TanStack / Zustand (change 3). Populates the change-1 `domain/` +
`gateway/` stubs. Real-collaborator tests (the real `fake-agent` daemon at node level; pure reducer over
synthetic frames; `wait_until`, no sleeps).

## 1. The ColorRole generation + drift gate (token seam)

- [x] 1.1 Generate a `ColorRole` TS union from `app/src/styles.css` `@theme` (`--color-*` role names); wire a
  **drift gate** asserting the generated union matches `@theme` (the FE analogue of the wire drift gate).
- [x] 1.2 Define `Treatment` ⊆ `ColorRole`; a test asserts every `Treatment` value is a real `ColorRole`
  (token-existence) — a renamed/removed token fails CI. **Replace** the loose `ColorToken =
  \`--color-${string}\`` template type in the change-1 `domain/index.ts` stub with the generated `ColorRole`
  union (direct cutover — no loose type left alongside).

## 2. Domain layer (frontend-domain) — total functions, `satisfies Record<Enum,_>`

- [x] 2.1 `statusToChip(DomainStatus)` (round-bearing — "REVIEWING · R2"), `runStateToTreatment(RunState)`,
  `inboxSeverity(ConditionKind, ConditionCause|null)` (needs-you/FYI/ack; Escalation arm branches on
  `cause===Budget`; agrees with `InboxEntry.needs_you`), `needsYouCount`, cost-honesty (`CostFigure`→label;
  Unavailable→"no telemetry · ‹harness›"), `commandOutcomeTreatment(CommandOutcome)`. Each
  `satisfies Record<Enum, _>` + `never`-default.
- [x] 2.2 `ComposerState` union + `composerStateFor(runState, awaitingKind?, role, runPresent)` — total,
  `never`-defaulted on RunState AND AwaitingKind; the SendPrompt-vs-AnswerPrompt split (Question→SendPrompt;
  Permission→Approve|Deny, Menu→Choice via AnswerPrompt; Unknown/null→AwaitingText); OrchestratorDirective (no
  free-text send); Halt = Live→Stopped edge; "took over" = derived view tag (not an arm).
- [x] 2.3 `DockSource` union + `dockSourceFor(entity, roster)` — AgentRun iff inhabiting role ∈ {Captain,
  Engineer, Reviewer, Scout, ConflictResolver, BoardMember}; RootOrc/ProjectOrc excluded; Hub/Project →
  OrchestratorSurface.
- [x] 2.4 Supporting derivations: roster derivation (run↔EntityRef; bead merge-state = MergeState + live
  ConflictResolver RosterEntry), reach-mode target (`dockSourceFor(reachTarget ?? native)`), `railNodeStates`
  (data-driven done|active|pending), the idempotency-key rule (ULID-per-intent).
- [x] 2.5 `ChromeLabel` branded type + the closed `ChromeTerm` union (machine-truth strings structurally
  excluded). (The relabel MAP lives in the gateway, §3.)
- [x] 2.6 Tests: exhaustiveness (each map total; a synthetic enum-extension fails to compile is asserted via a
  type-level test), the ComposerState/DockSource derivation tables (every arm incl. Unknown await + Hub/Project
  non-conversational), inboxSeverity agrees with `needs_you`.

## 3. Gateway (frontend-gateway) — transport + pure fold + observable

- [x] 3.1 The real WS transport: `?token`+origin handshake (`daemonUrlFromLocation`), connect, the
  multi-`(project,topic)` subscription manager (ref-counted, demuxed; `Unsubscribe` on ref-count→0), reconnect
  re-`Subscribe{from:lastSeq}`, `Resync` handling. Resume in-memory across socket drop; cold-load on page
  reload. **The gateway issues the seed `Query`** (correlates `QueryResult` by `id`) — query-issuance is a
  gateway concern, not a hook concern.
- [x] 3.2 The **pure fold reducer** (`fold(state, ServerMessage)→state'`): seed from `QueryResult`, fold ordered
  `Delta.event` per `(project,topic)` with `Seq` gap-detection; Fleet durable/folded; AgentStream ephemeral +
  **bounded ring** + reconnect-seam (no false-complete). Fold the latest `AwaitingKind` per run (from
  `AgentAwaitingInput`) into the AgentRun source (G2).
- [x] 3.3 The `caused_by` → War-Log projection (`WarLogEntry{seq,event,entity (per-EventKind extraction,
  never-default), causedBy}` + `byCorrelation`); provenance only, NOT read-your-writes. `CommandResult`
  surfacing (Applied|Duplicate|Rejected).
- [x] 3.4 The **framework-agnostic observable** (`subscribe`/`getSnapshot`, zero React, no `@tanstack`),
  exposing folded projection + War-Log + a **typed connection-status union** (`Connecting|Connected|
  Reconnecting|Disconnected` — the headless half of the R9 degraded shell; replaces the deleted `ws-client.ts`
  `ConnectionStatus` string). The Fantastical relabel map (`Record<ChromeTerm, ChromeLabel>`, Standard values now).
- [x] 3.5 Tests: the reducer over **synthetic frames** (gap / out-of-order / duplicate / Resync-mid-stream /
  ephemeral-reconnect-seam / caused_by pass-through) — deterministic unit; the real transport vs the real
  `fake-agent` daemon at node level (connect+auth, Snapshot→Delta, forced drop→reconnect→resume), `wait_until`,
  no sleeps, no Chromium.

## 4. Direct cutover + integration

- [x] 4.1 **Delete** `app/src/ws-client.ts` + `app/src/useDaemon.ts`; re-point the walking-skeleton view
  (`App.tsx`/`StreamedPane.tsx`) at the gateway (minimal surface — AgentOutput still renders). No second
  transport survives.
- [x] 4.2 Keep the `gateway`-sole-`@orc/protocol`-value-importer dep-cruiser rule armed + fixture-proven;
  `domain` imports wire **types** only (type-only carve-out). **Correct the stale `.dependency-cruiser.cjs`
  comment** that predicts the rule "ACTIVATES in change (2)" — it stays dormant-but-correct (the protocol
  barrel is `export type *`; change 2 imports types only; no value is manufactured to light it). The
  walking-skeleton e2e stays green.

## 5. Validate

- [x] 5.1 `openspec validate add-frontend-domain-and-gateway --strict`.
- [x] 5.2 `pnpm -r build` + `pnpm -r lint` (anti-slop + dep-cruiser) green; `tsc --noEmit`; vitest (domain
  exhaustiveness + the gateway reducer + the ColorRole drift gate) green; the node-level real-daemon transport
  test green; `pnpm e2e` walking-skeleton green; `no-v1-survivors` green.

## Out of scope (homed)

- TanStack Query / Zustand / React hooks + ALL components/primitives/Storybook → **change 3**.
- Optimistic-update reconciliation (caused_by is provenance; read-your-writes = synchronous `CommandResult`).
- ANSI/alt-screen parse + the stream-render primitive → **change 3**.
- Shell/LayoutShell/routing → **change 4**; full Fantastical strings + light theme → **Phase 8**.
