# frontend-hooks-bridge Specification

## Purpose
TBD - created by archiving change add-frontend-hooks-and-stream. Update Purpose after archive.
## Requirements
### Requirement: The hooks layer bridges the gateway observable via useSyncExternalStore — no TanStack, no Zustand
The hooks layer (`app/src/hooks/**`) SHALL bind the change-2 gateway observable to React via
**`useSyncExternalStore(gateway.subscribe, gateway.getSnapshot)`** and expose **view-models** to the View
layer (no JSX in hooks). It SHALL NOT import `@tanstack/*` or `zustand`: the gateway already IS the normalized
in-memory projection, the subscriber fan-out, and the reconnect-resume model, so a query/cache library would
be a second store duplicating the projection (the daemon pushes authoritative deltas — there is no fetch
lifecycle to manage). Projection reads SHALL flow through the gateway's seed-query→fold→snapshot path (the
gateway issues the seed `Query` and folds `QueryResult` into the snapshot) — there SHALL be no separate
fetch/query hook idiom. **3b adds zero new runtime dependencies.** (The deployed `view ⊀ @tanstack` /
`domain ⊀ @tanstack` dep-cruiser rules stay armed, now guarding against re-introduction.)

#### Scenario: React reads the gateway snapshot directly
- **WHEN** a hook needs daemon state
- **THEN** it derives via `useSyncExternalStore(gateway.subscribe, () => select(gateway.getSnapshot()))` — not
  via a TanStack query or a Zustand mirror; no second copy of the projection exists

### Requirement: The bridge hook set
The layer SHALL provide: **`useProjection<T>(selector)`** (the one bridge, with a **stable selector identity**
so an unrelated delta does not re-render an uninterested consumer), **`useTopic(project, topic)`** (a
mount-scoped effect over the gateway's ref-counted `subscribeTopic`, unsubscribing on unmount; Strict-Mode
double-mount safe via the gateway ref-count), **`useConnection()`** (the typed `ConnectionStatus`),
**`useCommand()`** (mints `newIdempotencyKey()` per distinct intent — reused on retry — calls
`gateway.sendCommand`, and surfaces the `CommandResult` `Applied|Duplicate|Rejected{reason}` via a snapshot
selector; **no optimistic mutation layer** — read-your-writes from the authoritative outcome + the folded
deltas), and the **domain-derivation hooks** `useComposerState(run)` / `useDockSource(entity)` / `useWarLog()`
/ `useInbox()` / `useAgentStream(run)` (each delegating to the pure `domain/` derivations or the parser — no
non-trivial computation in hook bodies, per the layer rule).

#### Scenario: A rejected command surfaces an inline error, not an optimistic rollback
- **WHEN** `useCommand()` issues a command the daemon rejects
- **THEN** the matching `commandResults[key]` selector yields `Rejected{reason}` (rendered as an inline error);
  `Applied`/`Duplicate` are silent — there is no optimistic `setQueryData` to roll back

#### Scenario: An unrelated delta does not thrash an uninterested hook
- **WHEN** a delta changes one `(project, topic)` slice
- **THEN** a `useProjection` selecting a different, unchanged slice returns a stable reference and does not
  re-render (selector stability is a tested acceptance item)

### Requirement: Hooks return view-models; the connected composition is deferred
Each hook SHALL return a **plain view-model** (data, no JSX) that a props-only `view/` component renders. The
View layer SHALL remain props-only (Storybook-renderable from fixtures with no gateway). The **connected
composition** (a hook call + a primitive/molecule render) is a **Phase-5 screen / composition-root concern**
— 3b introduces **no fifth `features/`/`containers/` layer**; for 3b's scripted lane a thin test-harness
composition root (like the walking-skeleton `App.tsx`) wires one live molecule.

#### Scenario: A view-model hook feeds a props-only molecule without a new layer
- **WHEN** the bead-card is exercised
- **THEN** `useBeadCard(runId)` returns a fully-resolved `BeadCardVM` (incl. parsed stream lines) and the
  props-only `<BeadCard {...vm}/>` renders it — with no hook import inside `view/` and no new layer introduced

