# Change: Add the design-system foundation (Phase-4 frontend change 1)

## Why

Phase 4 (frontend) begins. Before any component or screen, the frontend needs its **design-token foundation
and its enforcement constitution** — the layer every later change is built on: the Tailwind v4 `@theme`
tokens (ported from the visual reference), the anti-slop rules made mechanical, and the four-layer
architecture boundary. The current `app/` is the Phase-0 walking skeleton with **placeholder `@theme` tokens
that contradict the design SoT** (`--color-canvas:#0b0e14`, `--color-accent:#00ff88` vs the real
`#0a0a0b`/`#5bd06b`) and **no eslint / cva / dep-cruiser** at all. This change establishes the real
foundation so changes (2) Domain+gateways, (3) primitives+Storybook, and (4) shell are written against a
correct, enforced base — never inventing a hex or leaking business logic into a view. The scope below is the
**architecture-board-resolved** form (the token-pipeline, anti-slop-enforcement, dep-cruiser, and
token-completeness forks were deliberated; see `design.md`).

## What Changes

Two **new capability specs** (no backend touched; the wire types are consumed, not changed; no migration):

- **ADD `design-tokens`** — the `@theme` contract. A **hand-ported, two-tier** token system: a **raw palette**
  (the literal SoT values from the reference `hifi.css` / Design Spec §2–4) and a **semantic role tier** (the
  *only* tokens components may reference), structured so a Phase-8 light theme is an additive role-remap, not
  a rewrite (`@custom-variant dark` is the reserved seam; **no theming engine now**). The role tier is
  **complete for the orchestration surfaces** — a named token per `RunState`/`AwaitingKind`/`DomainStatusKind`
  /`ConditionKind`/`ConditionCause` variant (all `--color-*`-namespaced so Tailwind v4 generates the
  utilities) — including the distinctions the flat palette can't yet make: **Stalled ≠ Dead**,
  **Awaiting-Question ≠ Awaiting-Choice** (keyed to `AwaitingKind`, incl. `Unknown`), soft **BudgetAlert ≠
  hard-cap meter-amber**,
  **FYI ≠ needs-you ≠ ack**, and first-class **cost-unavailable / estimated** honesty tokens. **Green is
  exposed ONLY through role-doors** (`--color-live`, `--color-primary-action`, `--color-stream-success`,
  `--color-phase-active`) so green-discipline is structural. The type scale, radii, and motion keyframes
  (`orcblink`, `orcpulse`, 120ms transitions) are ported; **fonts are self-hosted** (Inter + JetBrains Mono —
  no Google-CDN `@import`, local-first). `styles.css` holds only `@theme`/`@keyframes`/`@layer base`. A
  one-time **token-parity test** asserts every value against the Design Spec table (fidelity gate).
- **ADD `frontend-architecture-enforcement`** — the constitution. The **canonical numbered anti-slop register**
  (reconcile the spec's prose rules + ADR-008 into one set) with a **per-rule enforcement-tier table**
  (typed-primitive | lint | visual-regression | review); the **lint rules that ship NOW** (no raw color
  outside `@theme`, no shadow/glow utilities, no arbitrary font-size, no hand-rolled CSS, green-discipline,
  **no-emoji/no-unicode-glyph** + the Lucide dependency, plus the table-stakes React baseline
  `react-hooks` + `jsx-a11y`);
  the **four-layer `dependency-cruiser` boundaries** (`domain` ⊀ react/tanstack/gateway; `view` → domain
  *types* only; `gateway` the sole `@orc/protocol`-value importer) with the seed folder skeleton + **negative
  fixtures** that prove the gate fails on a forbidden import; and the **`cva` variant vocabulary** (the
  tinted-chip tone map with **no green codomain for status**, the surface-elevation step scale) as typed pure
  config — the design vocabulary the change-(3) primitives consume.

**Ships ZERO components** (R13 "extract on 2nd use"; primitives are change 3). **Deferred (homed):** Storybook
+ visual-regression + `tailwind-merge`/`cn()` → **change (3)** (they need rendered components — their
subjects — to be non-vacuous; the classification table records this); the **Fantastical `ChromeLabel` brand +
relabel map** → **change (2)** (it lives in the gateway, before any chrome label is authored in change 3);
light theme → **Phase 8**.

## Impact

- **New capability specs:** `design-tokens`, `frontend-architecture-enforcement` (first frontend specs; all
  prior specs are backend). No deployed spec modified; no store migration; the wire `protocol` is consumed
  unchanged.
- **`app/` tooling:** add `class-variance-authority`, eslint (flat config) + the anti-slop lint rules +
  `dependency-cruiser`, self-hosted font packages; introduce the four-layer folder skeleton
  (`domain/ gateway/ view/ hooks/`) + negative-fixture tests; the `@theme` port replaces the placeholder
  tokens in `app/src/styles.css` (**direct cutover** — no placeholder token survives; the walking-skeleton
  `StreamedPane`/`App` are minimally updated to reference semantic tokens so lint passes repo-wide, pending
  their replacement in changes 2/4).
- **CI gates added now:** `types → lint (anti-slop) → dep-cruiser (layer boundaries, proven by negative
  fixtures) → the token-parity test`. (Storybook/visual-regression/axe/RTL gates arrive in change 3.)
- **Out of scope (homed):** all components/primitives (change 3); Domain maps binding wire enums → these
  tokens (change 2, via `satisfies Record<Enum, Token>` so a new wire variant fails the build until it gets a
  token); the shell/routing (change 4); light theme (Phase 8).
