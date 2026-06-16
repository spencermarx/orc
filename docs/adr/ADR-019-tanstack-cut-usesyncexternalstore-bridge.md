# ADR-019: TanStack Query (and Zustand from 3b) are cut — the gateway is the store; `useSyncExternalStore` is the bridge

- **Status:** **Accepted**
- **Source of truth:** [`frontend-hooks-bridge`](../../openspec/specs/frontend-hooks-bridge/spec.md) + [`frontend-stream-parser`](../../openspec/specs/frontend-stream-parser/spec.md) (Phase 4, change 3b — the React binding layer + the ANSI parser)
- **Supplements / supersedes:** the forward claim in [ADR-017](ADR-017-gateway-framework-agnostic-observable.md) that "TanStack Query (durable Fleet cache) and Zustand (ephemeral AgentStream ring) enter only in the change-3 hooks" — **superseded**: the hooks bridge via `useSyncExternalStore`, no TanStack, no Zustand. Records the [phase-4 plan §1.5 change-3b board rulings](../../v2-specs/_planning/phase-4-frontend-plan.md); extends [ADR-012](ADR-012-layered-react-storybook-first.md)

## Context
ADR-017 shipped the gateway as a framework-agnostic observable (`subscribe`/`getSnapshot`, the pure
fold, reconnect-with-resume, gateway-owned seed-query issuance, the ref-counted `(project, topic)`
subscription manager) and *pinned* the React data layer to "TanStack Query (durable) + Zustand
(ephemeral)" in the change-3 hooks. By the time 3b began, the gateway had already absorbed every job
those libraries were meant to do. A 4-member board (architect / data-modeler / principal-eng /
lead-AI-eng) re-examined the seam before any hook was scaffolded.

The decisive observation: **TanStack Query's only value is the request/response fetch lifecycle**
(`queryFn`, staleness, refetch, mutations) — and there is **no fetch here**. The daemon pushes
authoritative `Snapshot`/`Delta`/`QueryResult` frames; the gateway folds them into a normalized
in-memory projection and fans out to subscribers. Keeping TanStack would mean a **second store
duplicating the gateway projection** behind a sync seam that can drift — the read-model-duplication
anti-pattern (a cousin of the DTO-remapper ADR-017 already blocks). Zustand's only legitimate role is
**ephemeral *shell* view-state** (dock open/reach/Bento⇄Graph/back-stack) — a Phase-5 shell concern,
not a 3b data concern.

## Decision
**TanStack Query is cut (unanimous); Zustand is cut from 3b (majority).** The hooks layer
(`app/src/hooks/**`) bridges the gateway observable into React with React 19's
**`useSyncExternalStore(gateway.subscribe, () => select(gateway.getSnapshot()))`** plus thin selector
hooks that return **view-models** (no JSX). Selector stability (a cached `(snapshot, value)` pair) keeps
an uninterested consumer from re-rendering on an unrelated delta. Projection reads flow through the
gateway's seed-query→fold→snapshot path — there is **no separate fetch/query hook idiom**; a
`queryResults[id]` selector narrows `QueryResultKind` exhaustively. `useCommand` mints a ULID per intent
and surfaces the authoritative `CommandResult` (`Applied`/`Duplicate` silent, `Rejected{reason}` inline)
— **no optimistic layer**. **3b adds zero new runtime dependencies.** The deployed `view ⊀ @tanstack` /
`domain ⊀ @tanstack` dep-cruiser rules stay armed, now guarding against re-introduction.

*If a future phase adds genuine request/response REST (a file picker, etc.), reconsider scoped to that
surface only — nothing in Phase 4 is that.*

## Realization
Landed in the **frontend hooks bridge + ANSI parser change** (Phase 4, change 3b): `useProjection`
(the one bridge, stable-selector), `useTopic` (mount-scoped, ref-counted, Strict-Mode-safe),
`useConnection`, `useCommand`/`useCommandResult`, and the view-model hooks `useAgentStream` /
`useComposerState` / `useDockSource` / `useWarLog` / `useInbox` / `useBeadCard`. The ANSI/alt-screen
parser is a hooks-owned pure module (not the byte-honest gateway), feeding the props-only
`TerminalStream`; the bead mini-terminal card is a props-only `view/` molecule fed by `useBeadCard`
(no fifth `features/` layer — the connected composition is a Phase-5 / composition-root concern). The
ADR-017 forward claim and the stale "TanStack passive cache + Zustand ephemeral" plan prose were
rewritten in a direct cutover.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
