## Context

Phase-4 change (1): the design-token + enforcement foundation, the first frontend change. The visual SoT is
`v2-specs/_design-workspace-orc-ui-v2/project/hifi.css` (a Claude-Design *export* — a throwaway prototype:
`:root` tokens + a class-based skin) layered with `wireframe.css`; the rules SoT is `Orc Design Specification.md`
(§1 anti-slop, §2–6 tokens). Current `app/` is the Phase-0 walking skeleton (React 19 + Vite 6 + Tailwind v4;
placeholder `@theme` tokens that contradict the SoT; no eslint/cva/dep-cruiser). A 4-member arch board (lead
architect · lead frontend/design-systems · lead AI eng · Martin Fowler) deliberated the scope; this records
the converged decisions.

## Decisions (the forks, resolved by the board)

- **F1 — Token pipeline: HAND-PORT once; do NOT generate (unanimous).** `hifi.css` is a disposable export;
  generating `@theme` from it couples the production design system to an artifact we delete (Speculative
  Generality / "coupling-to-a-corpse"). The token set is ~30 values, ~90% mechanical. Hand-port into `@theme`;
  guard transcription with a one-time **token-parity test against the Design Spec §2–4 table** (the durable
  SoT — not `hifi.css`); rendered fidelity is proven later by visual-regression (change 3). `hifi.css` stays
  in `v2-specs/` as a visual reference, never imported.
- **F4 — Two-tier token structure, dark-only, thin (unanimous; the highest-rework-risk decision).** A **raw
  palette** tier (theme-invariant value names) and a **semantic role tier** (role-named aliases). **Components
  reference ONLY the semantic tier.** Dark is the shipped default; `@custom-variant dark` is declared as the
  reserved seam so a Phase-8 light theme is an additive remap of the ~20 role aliases — **zero component
  churn**. Build the alias layer, NOT a runtime theming engine / second palette (YAGNI). Flattening to one
  tier is the decision that would force a library-wide find-replace later — so it is fixed here.
- **F3 / F3b — ZERO components in change (1) (unanimous).** R13: extract a primitive on its 2nd real use;
  primitives are change (3), Storybook-proven. A `StatusChip`/`Surface` built now has zero call-sites —
  premature abstraction. Change (1) ships the **cva variant *vocabulary*** (typed pure config: the tinted-chip
  tone map, the surface-elevation step scale) — the "make-the-wrong-thing-un-typeable" *seed* — but no React.
- **Storybook + visual-regression: DEFER to change (3) (board majority over the frontend lens).** The
  visual-regression anti-slop tier (no-box-in-box, no-floating-card-soup, no-dead-vertical-space) enforces
  against *rendered layouts* that do not exist until components (change 3). A change-(1) snapshot of a token
  swatch sheet is a **vacuous gate** (token fidelity is already covered by the parity test) — false assurance.
  Storybook stands up in (3) with its first real subjects. `tailwind-merge`/`cn()` likewise defers (only
  needed when components compose variants). **Nothing is silently deferred:** the anti-slop classification
  table (below) ships now and records each rule's enforcement tier + the change it lands in.
- **dep-cruiser (R4): land NOW, made honest by negative fixtures (Architect's resolution of Fowler's "vacuous
  gate" objection).** The §1.5 plan names dep-cruiser in change (1), and the layer boundaries are exactly the
  constitution changes (2)–(3) are written against. A rule over empty folders is vacuous — so change (1)
  scaffolds the **four-layer folder skeleton** (`domain/ gateway/ view/ hooks/`) and ships **negative-fixture
  tests** that assert the gate FAILS on a forbidden import (`domain/` importing `react`; `view/` importing the
  gateway). The boundaries are coarse and stable (independent of the layers' internal shape), so no churn when
  changes (2)–(3) populate them.
- **Token completeness + structural green-discipline (AI-eng — the major refinement).** The port is NOT just
  the 4-hue palette: the orchestration surfaces need a **complete role-keyed semantic set** so change-(2)
  Domain maps are total (`satisfies Record<Enum, Token>` → a new wire variant fails the build until it gets a
  token) and change-(3) primitives bind a token, never a hex. The set MUST include distinct named tokens where
  the flat palette conflates semantics:
  - `--state-stalled` ≠ `--state-dead` (§28 recoverable-vs-terminal; both red today),
  - `--state-awaiting-question` ≠ `--state-awaiting-choice` (free-text vs the typed Permission/Menu answer),
  - `--budget-alert` (soft FYI) ≠ `--budget-overcap` (the hard-cap meter amber — §5 "the only place cost
    touches a status color") — the most dangerous conflation,
  - `--cond-needs-you` / `--cond-fyi` / `--cond-ack` (so PlanInvalidated/Capacity/BudgetAlert/GoalComplete
    don't inflate "needs you" by color),
  - `--cost-known` / `--cost-estimated` / `--cost-unavailable` (the "no telemetry · ‹harness›" honesty —
    structurally muted, never $0),
  - `--state-idle` (quiet nub ≠ absent), `--attention-tint` (warm amber, separate from `--status-blocked`
    red), `--seam-reconnect` / `--shell-degraded` (R8/R9 honesty).
  **Green-discipline is made structural:** green is published ONLY as role-doors (`--color-live`,
  `--color-primary-action`, `--color-stream-success`, `--color-phase-active`) — there is no generic `green`
  utility surface — and the `cva` `tone` axis has **no green codomain** for status/needs-you. A change-(3)
  author cannot put green on a "needs you" element. (Where the spec is silent on a treatment-distinction, the
  token set still exposes *distinct named tokens* — possibly same base hue + a treatment modifier — so the
  distinction is representable; the concrete treatment follows §28/§17 intent.)
- **Anti-slop classification table (R12 / F6 — the canonical register, a change-(1) artifact).** Reconcile
  the spec §1 prose (9) + ADR-008 (11, hoisting green-discipline + tinted-chip from §2) into ONE numbered set,
  each rule classified by enforcement tier and the change it lands in:

  | # | Rule | Tier | Lands |
  |---|------|------|-------|
  | 1 | tinted-chip (status = 6–15% tint + status text) | typed-primitive (cva vocab now; component ch.3) | vocab ch.1 / enforce ch.3 |
  | 2 | green-discipline (green = live/primary only) | typed-primitive + lint | role-doors + lint **ch.1** |
  | 3 | no-pill-inflation (no saturated pills) | typed-primitive | vocab ch.1 / component ch.3 |
  | 4 | no-glow (halos only) | lint | **ch.1** (ban `shadow-*` except halo/overlay tokens) |
  | 5 | no-oversized-type (weight+color, scale 9.5–14) | lint | **ch.1** (ban arbitrary `text-[..]`) |
  | 6 | no-mono-everything (mono = machine truth) | lint + review | lint **ch.1** / review ongoing |
  | 7 | no-raw-color (color only from `@theme`) | lint | **ch.1** (ban hex/rgb literals + `*-[#..]`) |
  | 8 | ⌘K-is-a-button-not-a-fake-input | typed-primitive | component ch.3 |
  | 9 | no-chatbot-bubbles (terminal entries) | typed-primitive + review | component ch.3 |
  | 10 | no-box-in-box / no-floating-card-soup | visual-regression (+ Surface primitive partial) | enforce ch.3 |
  | 11 | no-dead-vertical-space (dense/IDE-like) | visual-regression + review | enforce ch.3 |

  So change (1) ships the lint tier (#2,4,5,6,7) + the cva vocabulary seed (#1,2,3) + the full table; the
  typed-primitive and visual-regression enforcement land in change (3) with the components — documented, not
  silent.
- **Two capability specs (Architect).** `design-tokens` (the value-bearing token contract — stable) is kept
  separate from `frontend-architecture-enforcement` (the rules/constitution — extended by changes 2–3).

## Audit revisions (applied after scaffolding)

An adversarial audit (grounded in the wire bindings + Tailwind v4 semantics) corrected four things, now in the
specs/tasks: **(1) Tailwind v4 namespace** — the semantic orchestration tokens were named `--state-*`/`--cond-*`
etc., which do NOT generate utilities; renamed the whole semantic tier to `--color-*` (consistent with the
`--color-live` role-doors), radii `--radius-*`, type `--text-*`, motion `--animate-*`. **(2) Awaiting keying**
— the Question/Choice split is `AwaitingKind` (Permission|Question|Menu|Unknown), NOT `RunState`'s single
`Awaiting`; re-keyed + `Unknown` covered. **(3) `ConditionCause` coverage** made explicit (Budget→budget,
Dead→state-dead, rest→cond-needs-you) so the change-2 `Record<ConditionCause,Token>` is provably total.
**(4) Missing foundation** added: a **no-emoji/no-unicode-glyph lint + the Lucide dependency** (the skeleton
ships a `●` glyph), the **`react-hooks` + `jsx-a11y` eslint baseline**, a **`--color-ring-focus`** token
(keyboard-first; not green), tsconfig/vite **path aliases** for the four layers, and an explicit deferral note
for `LifecyclePhase`/`AgentRole`/`Harness` (rendered via ink/label/nub, not status hues). Confirmed: the
**walking-skeleton spec needs no MODIFIED delta** (its contract is behavioral; the token cutover changes only
`className`s, and the `data-testid` selectors are preserved).

## Risks / Trade-offs

- **Token-tier structure is load-bearing for every later change** (Fowler's flagged rework risk). *Mitigation:*
  the two-tier raw→semantic split + the completeness requirement are pinned as `design-tokens` requirements +
  the parity test; the `satisfies Record<Enum,Token>` exhaustiveness contract (change 2) makes gaps a compile
  error.
- **dep-cruiser over a near-empty tree could be vacuous.** *Mitigation:* the negative-fixture tests + the seed
  skeleton make the gate demonstrably catch a violation on day one.
- **The walking skeleton must survive the `styles.css` cutover + new lint.** *Mitigation:* minimally update
  `StreamedPane`/`App` to semantic tokens (no placeholder token or lint violation survives); they are replaced
  wholesale in changes (2)/(4).

## What's deferred (homed, not floating)

- Storybook + visual-regression + `tailwind-merge`/`cn()` + ALL components/primitives → **change (3)**.
- Domain maps binding wire enums → these tokens (`satisfies Record<Enum,Token>`) → **change (2)**.
- The Fantastical `ChromeLabel` brand + relabel map → **change (2)** (gateway; before any chrome label exists).
- Light theme (the second palette + the swap) → **Phase 8** (only the `@custom-variant dark` seam ships now).
