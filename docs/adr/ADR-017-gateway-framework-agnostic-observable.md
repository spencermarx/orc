# ADR-017: The gateway exposes a framework-agnostic observable (the WS→hook seam)

- **Status:** **Accepted**
- **Source of truth:** [`frontend-gateway`](../../openspec/specs/frontend-gateway/spec.md) (Phase 4, change 2 — the anti-corruption gateway), with the consumed maps in [`frontend-domain`](../../openspec/specs/frontend-domain/spec.md)
- **Supplements:** [phase-4 plan §1.5 F1/F2](../../v2-specs/_planning/phase-4-frontend-plan.md), [high-level plan §5.5](../../v2-specs/_planning/orc-rewrite-high-level-plan.md); realizes the client half of [ADR-011](ADR-011-wire-resume-monotonic-sequence.md)

## Context
The boundary between the WebSocket transport/fold and the React data layer is the **highest-rework-risk
seam** of Phase 4 (Fowler, arch board). Two failure modes bracket it: **baking a React cache**
(TanStack Query / Zustand) **into the gateway** makes the headless half un-testable at node level and
violates the four-layer boundary (ADR-012); **over-engineering a bespoke reactive-store framework**
re-invents what a typed callback registry already gives. The fold + `Seq` gap-detection + `Resync`
handling must also stay a **pure function** so it is exhaustively unit-testable without a socket.

## Decision
The gateway exposes its folded projection + War-Log + a **typed connection-status union** as a
**framework-agnostic observable** — `subscribe(listener) → unsubscribe` + `getSnapshot()` (the
`useSyncExternalStore` shape, **zero React import, no `@tanstack`**). The fold is a **pure reducer**
behind a narrow `Transport` seam; the real WebSocket implementation ships and is tested against the real
`fake-agent` daemon (a real collaborator, not a mock). **TanStack Query (durable Fleet cache) and
Zustand (ephemeral AgentStream ring) enter only in the change-3 hooks** that *adapt* this observable via
`useSyncExternalStore` / `setQueryData`. The gateway imports the wire types **directly as the domain
types** — no parallel DTO hierarchy (a field-renamed copy is the DTO-remapper anti-pattern, structurally
blocked by the type-only `dependency-cruiser` rule). Read-your-writes is the synchronous `CommandResult`;
`caused_by` is provenance only, and optimistic-update reconciliation is **not** built (it may never be).

## Realization
Landed in the **Domain + gateway change** (Phase 4, change 2): the `Gateway` observable, the ref-counted
multi-`(project, topic)` subscription manager, reconnect-with-resume, gateway-owned seed-query issuance,
the pure fold (Fleet-durable roster + the per-run `AwaitingKind` fold (G2) + the ephemeral bounded ring),
the `caused_by` → War-Log projection, and the typed connection-status union (replacing the deleted
`ws-client.ts` ad-hoc string). The walking skeleton was cut directly over to it (the Phase-0 transport
deleted, no second transport surviving). The TanStack/Zustand adapters are pinned to change 3, so 3–4
stay additive.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
