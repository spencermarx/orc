# Change: Add the frontend Domain layer + the anti-corruption gateway (Phase-4 frontend change 2)

## Why

Phase-4 change (1) shipped the design tokens + enforcement constitution. Change (2) is the **pure-TS headless
half** the components (change 3) and shell (change 4) sit on: the **Domain layer** (total functions over the
wire enums, consuming change-1 tokens) and the **anti-corruption gateway** (the WS transport + the
Snapshot/Delta fold + the Fantastical relabel). It ships **ZERO React components** — no TanStack, no Zustand,
no hooks-as-React (those are change 3). It is unit-testable headlessly and integration-testable against the
real `fake-agent`-driven daemon. The scope below is the **architecture-board-resolved** form (the gateway
output shape, transport/test strategy, the Domain-map↔token seam, ComposerState/DockSource derivation, and
ChromeLabel forks were deliberated — see `design.md`).

## What Changes

Two **new capability specs** (no backend touched; the wire `protocol` is consumed unchanged; no migration):

- **ADD `frontend-domain`** — pure-TS, React-free total functions over the **closed wire enums**, each
  `satisfies Record<Enum, _>` so a new wire variant is a **compile error in Domain** (the FE analogue of the
  backend's exhaustive match): `statusToChip(DomainStatus)` (round-bearing — "REVIEWING · R2"),
  `runStateToTreatment`, `inboxSeverity(ConditionKind, ConditionCause|null)` (needs-you / FYI / ack — the
  `Escalation` arm branches on `cause === Budget`), `needsYouCount`, the cost-honesty mapping (`CostFigure` →
  "no telemetry · ‹harness›", never $0), `commandOutcomeTreatment` + the idempotency-key rule. The **`ComposerState`
  and `DockSource` discriminated unions + their derivations** (`composerStateFor`, `dockSourceFor` — R2/R3),
  the **roster derivation** (which run inhabits an `EntityRef`; the bead merge-state join), the **reach-mode
  target**, and the **lifecycle-rail node-state** derivation. Treatments return **role-token identifiers**
  (the `Treatment` type ⊆ a **generated `ColorRole` union** extracted from `styles.css` `@theme` + a drift
  gate), never raw class strings; plus the branded **`ChromeLabel`/`ChromeTerm`** types.
- **ADD `frontend-gateway`** — the THIN anti-corruption boundary (it imports the ts-rs wire types directly —
  **no parallel DTO hierarchy**): the **real WS transport** (`?token`+origin handshake, connect, reconnect,
  `Resync` handling, the multi-`(project,topic)` subscription manager), the **pure fold reducer** (seed from
  `QueryResult`, fold ordered `Delta.event` per `(project,topic)` with **`Seq` gap-detection**; Fleet =
  durable/resumable, AgentStream = ephemeral/bounded-ring/non-resumable with an honest reconnect seam — R8),
  the **per-run `AwaitingKind` fold** (from `AgentAwaitingInput`, so `AwaitingChoice` is reachable — G2), the
  **`caused_by` → War-Log projection** (provenance, NOT a reconciliation contract — R9), **`CommandResult`
  surfacing** (`Applied|Duplicate|Rejected`), the **Fantastical relabel map** (Standard values now), all
  exposed as a **framework-agnostic observable** (subscribe/getSnapshot; React-free).

**Direct cutover:** `app/src/ws-client.ts` + `app/src/useDaemon.ts` (the Phase-0 throwaway transport) are
**deleted** and replaced by the gateway; the walking-skeleton view (`App.tsx`/`StreamedPane.tsx`) is minimally
re-pointed at the gateway so the **walking-skeleton e2e stays green** (now proving the real transport). The
**dormant `gateway`-sole-`@orc/protocol`-value-importer dep-cruiser rule** stays armed + fixture-proven (the
protocol barrel is `export type *` today — no value to import; exhaustiveness uses the types).

## Impact

- **New capability specs:** `frontend-domain`, `frontend-gateway`. No deployed spec modified; no migration; the
  wire `protocol` is consumed unchanged.
- **`app/` changes:** populate `app/src/domain/**` + `app/src/gateway/**` (the stubs from change 1); add the
  `ColorRole` generation + drift gate (from `styles.css`); delete `ws-client.ts`/`useDaemon.ts`; re-point the
  walking-skeleton view onto the gateway.
- **Tests:** the fold/gap-detection/Resync **pure reducer over synthetic frames** (unit) + the **transport
  against the real `fake-agent` daemon at node level** (integration, no Chromium, `wait_until`, no sleeps);
  exhaustiveness tests (`satisfies Record<Enum,_>`); the `Treatment`→`ColorRole` token-existence test; the
  ComposerState/DockSource derivation table tests; the walking-skeleton e2e re-pointed + still green.
- **Out of scope (homed):** TanStack Query / Zustand / React hooks + ALL components/primitives/Storybook →
  **change 3**; the WS→Query bridge + optimistic-update reconciliation (caused_by is provenance; read-your-
  writes is the synchronous `CommandResult`) → change 3/4 (and optimistic reconcile may never be built);
  ANSI/alt-screen parse + the stream-render primitive → change 3 (the gateway models the two topics + the
  bounded ring now); shell/LayoutShell/routing → change 4; full Fantastical strings + light theme → Phase 8.
- **Wire gaps recorded (not faked):** `AwaitingKind` reaches the client only via `AgentAwaitingInput` (folded
  by the gateway per-run; if folding proves insufficient, escalate a wire addition — never guess the kind);
  deltas carry **no command-id back-reference** (so `caused_by` is provenance, read-your-writes is the
  synchronous `CommandResult` — optimistic reconciliation stays best-effort/deferred).
