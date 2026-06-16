# ADR-021: SPA-only TanStack Router; the breadcrumb is the canonical back-stack, not browser history

- **Status:** **Accepted**
- **Source of truth:** [`frontend-shell-routing`](../../openspec/specs/frontend-shell-routing/spec.md) (Phase 4, change 4a — the structural shell + routing)
- **Supplements / extends:** [ADR-019](ADR-019-tanstack-cut-usesyncexternalstore-bridge.md) (TanStack *Query* is cut — this records that TanStack *Router* is the opposite call), [ADR-012](ADR-012-layered-react-storybook-first.md) (the layered composition root), [ADR-009](ADR-009-shared-core-two-shells.md) (the shell the route tree feeds). Records the [phase-4 plan §1.5 change-4a board rulings](../../v2-specs/_planning/phase-4-frontend-plan.md).

## Context
The structural shell needs a route tree for five canonical node types (`/`, `/inbox`, `/p/$projectId`,
`/p/$projectId/g/$goalId`, `/p/$projectId/g/$goalId/b/$beadId`) with deep-linking and nested layouts.
A 4-member board examined two seams before scaffolding: (1) whether to take a router dependency at all
given ADR-019 cut TanStack Query, and (2) who owns the breadcrumb/back model — the highest-rework-risk
seam in the change.

The decisive observations. **(1) Router ≠ Query.** TanStack Query was cut because there is no
request/response fetch (the gateway pushes + folds). A router solves a *different* problem — a typed
route tree, history sync, deep-link resolution, nested layouts that map onto the LayoutShell — none of
which the gateway projection does, so there is **no read-model duplication**. Hand-rolling a typed
router + history sync would be rebuilding it badly (a YAGNI inversion). The app is a **localhost
daemon + WS push** SPA: there is no server to render on, so it is **client-only / no-SSR** (hydration is
the gateway's seed-query path). **(2) The breadcrumb trap.** Conflating the breadcrumb back-stack with
**raw browser history** is the seam that silently rots: after a cross-hierarchy jump, browser-back goes
to the *jump origin*, but the breadcrumb must follow the *canonical parent chain*.

## Decision
**Adopt TanStack Router, SPA-only / no-SSR.** A single shell-agnostic route tree encodes the canonical
hierarchy as URLs (the path IS the hierarchy); route mains are placeholders in 4a (Phase-5 fills them).

**The breadcrumb is the canonical ancestor path of the current node — NOT raw browser history** (the
invariant fixed here, the mechanism pinned first with golden nav tests):

- **Breadcrumb = `canonicalCrumbs(currentNode)`** — chrome nouns via `relabel(ChromeTerm)`, machine-truth
  ids from route params, current segment primary + inert (no box).
- **Drill** = navigate to the child's canonical route (pushes a segment); **jump** = navigate to the
  target's canonical route (the breadcrumb re-derives to the target's path — that path *becomes* the
  back-stack). Both are the same primitive: `navigate(navTargetFor(location))`.
- **Clicking a segment** navigates to that segment's canonical ancestor route (the in-app back
  affordance) — after a jump it follows the canonical chain, **not** the jump origin.
- **The URL is always the current node's canonical path** (deep-linkable); **browser history is
  orthogonal** (the browser's own back is not the breadcrumb's).

**Mechanism (the apply-time choice): route-derived, not store-held.** The canonical back-stack is a pure
function of the current route match (`useNodeLocation` → `canonicalCrumbs`), so there is no parallel
history list to drift; the invariant holds for free. Routing state stays in the router (the shell store
holds only ephemeral UI chrome — never duplicated). `@tanstack/*` stays forbidden in `domain/`, `view/`,
**and `hooks/`** (dep-cruiser-armed) — the router is used **only** at the shell/route composition root;
TanStack *Query* and Zustand stay forbidden everywhere.

## Realization
Landed in the **shell + routing + LayoutShell change** (Phase 4, change 4a): the pure
[`canonicalCrumbs`](../../app/src/domain/navigation.ts) model + the route tree + `useBreadcrumbs`, pinned
by **golden nav tests** (drill-push, jump-rewrite-canonical, deep-link-seed, segment-click-back) over the
real router, plus the pure-model unit suite. One new runtime dependency (TanStack Router; the JS perf
ceiling was raised 90 → 140 kB to record its honest ~30 kB cost). The ⌘K **palette content**, the
**bento⇄graph toggle**, and the **bead picker** are Phase 5; the live Dock + the jump→`onSelectBead`
wiring are change 4b.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
