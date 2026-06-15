# The Anti-Slop Register (canonical)

> The one canonical, numbered anti-slop rule set for the Orc frontend — reconciling the Design
> Specification §1 prose rules with ADR-008 (hoisting green-discipline and tinted-chip out of §2 into the
> register). Each rule declares **exactly one primary enforcement tier** and **the change it lands in**.
> This is the index the whole anti-slop effort is keyed on. Authoritative spec:
> `openspec/specs/frontend-architecture-enforcement/`.

Enforcement tiers: **typed-primitive** (un-representable in the type system) · **lint** (fails CI) ·
**visual-regression** (snapshot diff against a rendered baseline) · **review** (human judgment).

| #  | Rule | What it forbids | Tier | Lands |
|----|------|-----------------|------|-------|
| 1  | tinted-chip | a status chip that isn't status-color text on a 6–15% tint | typed-primitive (cva vocab now; component later) | vocab **ch.1** / enforce ch.3 |
| 2  | green-discipline | green anywhere but live / primary-action / stream-success / phase-active | typed-primitive **+ lint** | role-doors + lint **ch.1** |
| 3  | no-pill-inflation | a saturated/solid-filled status pill | typed-primitive | vocab **ch.1** / component ch.3 |
| 4  | no-glow | `shadow-*` glow (halos/overlays only) | lint | **ch.1** |
| 5  | no-oversized-type | arbitrary / off-scale font sizes (only the `--text-*` steps) | lint | **ch.1** |
| 6  | no-mono-everything | `font-mono` outside an allowlisted machine-truth path | lint **+ review** | lint **ch.1** / review ongoing |
| 7  | no-raw-color | any hex/`rgb()`/`hsl()` literal, arbitrary color utility, or raw `--palette-*` token outside `@theme` | lint | **ch.1** |
| 8  | ⌘K-is-a-button-not-a-fake-input | the command trigger styled as a text input | typed-primitive | component ch.3 |
| 9  | no-chatbot-bubbles | your turns as speech bubbles (they are terminal entries) | typed-primitive + review | component ch.3 |
| 10 | no-box-in-box / no-floating-card-soup | nested heavy outlines; cards floating on cards | visual-regression (+ `Surface` primitive partial) | enforce ch.3 |
| 11 | no-dead-vertical-space | slack vertical space (an IDE is dense) | visual-regression + review | enforce ch.3 |

Two extra foundation rules ship with the lint tier in change (1):

| #   | Rule | What it forbids | Tier | Lands |
|-----|------|-----------------|------|-------|
| 7a  | no-emoji / no-unicode-glyph | emoji + glyph icon substitutes (icons are Lucide line icons) | lint | **ch.1** |
| 0   | no-hand-rolled-CSS | class definitions / `[data-*]` cascade outside `@theme`/`@keyframes`/`@layer base` | lint-tier (styles-purity test) | **ch.1** |

## What change (1) ships (this change)

- **Lint tier (#2, #4, #5, #6, #7, #7a):** the local ESLint plugin
  [`app/eslint-rules/anti-slop.ts`](../../app/eslint-rules/anti-slop.ts) — `no-raw-color`,
  `green-discipline`, `no-glow`, `no-oversized-type`, `no-mono-everything`, `no-emoji` — wired in
  [`app/eslint.config.ts`](../../app/eslint.config.ts) and run with `--max-warnings=0`. Proven live by
  [`app/tests/anti-slop-lint.test.ts`](../../app/tests/anti-slop-lint.test.ts). Rule #0 (no-hand-rolled
  CSS) is enforced by [`app/tests/styles-purity.test.ts`](../../app/tests/styles-purity.test.ts) (ESLint
  can't lint CSS).
- **React baseline (table stakes):** `eslint-plugin-react-hooks` (rules-of-hooks + exhaustive-deps,
  load-bearing for the view/hooks separation) and `eslint-plugin-jsx-a11y` (lint-tier accessibility; the
  heavier axe/RTL gate arrives with components in change 3).
- **typed-primitive *seed* (#1, #2, #3):** the green-free `cva` variant vocabulary
  ([`app/src/view/variants/`](../../app/src/view/variants/)) — tinted-chip tones with no saturated fill
  and no green codomain, plus the surface-elevation step scale. The **components** that wear it land in
  change 3 (R13 — extract on the 2nd real use).

## What defers (documented, not silently)

- **typed-primitive components (#1, #3, #8, #9):** change (3), with the primitives + Storybook.
- **visual-regression baselines (#10, #11):** change (3) — they enforce against *rendered layouts* that
  don't exist until components do; a change-1 swatch snapshot is a vacuous gate (token fidelity is already
  covered by the token-parity test).
- **`no-mono-everything` path allowlist:** the machine-truth path override arrives with the change-3
  terminal/stream primitive.

## Forward ledger — every change-1 deferral and where it lives

The consolidated index so nothing floats. Each deferral names its destination change/phase and the durable
doc that owns it (the archived `add-design-system-foundation` change is the historical record; these are the
live homes). The Phase-4 sequence is **(1) tokens + enforcement [this change] → (2) Domain + gateways → (3)
primitives + Storybook → (4) shell + routing**, per `v2-specs/_planning/phase-4-frontend-plan.md` §1.5.

| Deferred / not-yet-built | Destination | Owning durable home |
|---|---|---|
| Component primitives (status atoms, terminal block, lifecycle rail, composer, …) | change (3) | plan §1.5 + "Phase 4 delivers"; this register (typed-primitive tier) |
| Storybook + visual-regression baselines | change (3) | plan §1.5; `frontend-architecture-enforcement` register requirement |
| `tailwind-merge` / `cn()` (variant composition helper) | change (3) | plan §1.5 (only needed once components compose variants) |
| Icon wrapper component (16px / 1.9 stroke) | change (3) | `frontend-architecture-enforcement` spec (lint requirement) |
| axe / RTL accessibility gate | change (3) | `frontend-architecture-enforcement` spec (lint requirement) |
| `no-mono-everything` machine-truth path allowlist | change (3) | this register (above) + `eslint-rules/anti-slop.ts` |
| Domain status→treatment maps (`satisfies Record<Enum, Token>`) | change (2) | `design-tokens` spec R3; plan §1.5 R5/R6 |
| Anti-corruption gateway (Snapshot+Delta fold, `Seq` gap-detection) | change (2) | plan §1.5 R5/R6/R8; `app/src/gateway/` seed |
| Fantastical `ChromeLabel` brand + relabel map | change (2) | plan §1.5 R7 |
| `gateway-sole-protocol-value-importer` activation (when `@orc/protocol` exposes value exports) | change (2) | `app/.dependency-cruiser.cjs` rule comment (provably live today via fixture) |
| Shell + `LayoutShell` + routing + live data wiring | change (4) | plan §1.5; Design Spec §7 / §29 |
| `LifecyclePhase` / `AgentRole` / `Harness` rendering (ink / label / nub, not status hues) | change (3) | `design-tokens` spec R3 |
| Light theme (second palette + the swap) | Phase 8 | `design-tokens` spec R2; Design Spec §32 |
