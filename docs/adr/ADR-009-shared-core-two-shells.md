# ADR-009: Shared core + two responsive shells

- **Status:** **Accepted**
- **Source of truth:** [`frontend-shell-routing`](../../openspec/specs/frontend-shell-routing/spec.md) (Phase 4, change 4a — the structural shell + routing + LayoutShell)
- **Supplements:** [high-level plan §5.5](../../v2-specs/_planning/orc-rewrite-high-level-plan.md); extends [ADR-012](ADR-012-layered-react-storybook-first.md). The realization mechanism is recorded in [ADR-022](ADR-022-matchmedia-shell-selection-state-continuity.md).

## Context
Desktop and mobile must share logic without a media-query reflow rewrite. The two shells have
*structurally different region trees* (desktop sidebar + dock + multipane vs mobile bottom-tabs +
conversation-sheet), so a CSS dual-render would keep desktop chrome (the sidebar tree, hover
affordances) alive on a phone (violating Design Spec §29.1 "never cram desktop chrome on a phone"
plus a11y/focus hazards) and cannot honestly turn a right-edge dock into a pull-up sheet.

## Decision
**Shared core + two runtime `LayoutShell`s** selected by breakpoint from day one (mobile is **not**
deferred); the boundary is drawn in Phase 4 (change 4a) so native mobile (Phase 7) is additive, not a
rewrite. A `useViewport()` `matchMedia` hook mounts **exactly one** shell over one shared core (the
gateway provider, the shell store, the router); all session/view state lives in that shared core
**above** the shell swap, so crossing the breakpoint preserves route + back-stack + dock/reach + the
live subscription with no reconnect (the state-continuity invariant — [ADR-022](ADR-022-matchmedia-shell-selection-state-continuity.md)).
The two shells consume one props-only `ShellChrome`; the right-edge dock ⇄ pull-up conversation bar is
a re-composition, not a reflow.

## Realization
Landed in the **shell + routing + LayoutShell change** (Phase 4, change 4a): `DesktopShell` /
`MobileShell` (props-only `view/shell/` chrome over one `ShellChrome`), the `useViewport()` selector,
the shared-core `AppRoot`, and a breakpoint-crossing RTL continuity test (route + back-stack +
dock/reach preserved across a shell swap) + Storybook visual-regression of both shells at desktop &
mobile viewports. The live Dock presentation in both shells is change 4b.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
