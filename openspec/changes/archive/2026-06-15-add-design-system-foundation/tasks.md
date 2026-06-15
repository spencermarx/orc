# Tasks — Add the design-system foundation (Phase-4 change 1)

Frontend foundation; no backend touched, no migration. Ships ZERO components (R13). Establishes the token
contract + the enforcement constitution that changes (2)–(4) build on.

## 1. The `@theme` token system (design-tokens)

- [x] 1.1 Hand-port the **raw palette tier** into `@theme` in `app/src/styles.css` from the Design Spec §2–4
  (surfaces, seams, ink ramp, green + bright, status trio) — **direct cutover** of the wrong placeholder
  tokens (`--color-canvas:#0b0e14`, `--color-accent:#00ff88`); no placeholder survives.
- [x] 1.2 Add the **semantic role tier** under the `--color-*` namespace (so utilities generate — NOT
  `--state-*`): surface roles (canvas/bg/raised/panel/control), seam roles (×3), ink roles (×4), and the
  **complete orchestration role set** keyed to the REAL wire enums — `--color-state-{idle,working,awaiting,
  stalled,dead}` (RunState; stalled≠dead), `--color-await-{question,choice}` (AwaitingKind: Permission/Menu→
  choice, Question→question, Unknown→neutral fallback), the `DomainStatusKind` roles + `--color-attention-tint`
  (≠ `--color-status-blocked`), `--color-cond-{needs-you,fyi,ack}`, the explicit `ConditionCause` mapping
  (Budget→budget tokens, Dead→state-dead, rest→cond-needs-you), `--color-budget-{alert,overcap}`,
  `--color-cost-{known,estimated,unavailable}`, `--color-ring-focus` (not green), `--color-seam-reconnect`,
  `--color-shell-degraded`. Green published ONLY as `--color-{live,primary-action,stream-success,phase-active}`.
- [x] 1.3 Port the type scale (`--text-*`), radii (`--radius-*`), and motion keyframes (`--animate-*` +
  `orcblink`/`orcpulse`/120ms) into `@theme`/`@keyframes` under the utility-generating namespaces; declare
  `@custom-variant dark` as the reserved light seam (dark is the default). Keep `styles.css` to
  `@theme`/`@keyframes`/`@layer base` only.
- [x] 1.4 **Self-host** Inter + JetBrains Mono (vendored `@font-face`/font package in `@layer base`); remove
  the Google-Fonts `@import`. App renders type offline.
- [x] 1.5 **Token-parity test:** assert every `@theme` token resolves to its Design Spec §2–4 value (the
  fidelity gate — the Spec table is the SoT, not `hifi.css`, which is never imported).
- [x] 1.6 Record the **perf budget** (design-system/tooling bundle-size ceiling + the hand-port decision); wire
  a CI size check for the design-system layer.

## 2. The enforcement constitution (frontend-architecture-enforcement)

- [x] 2.1 Author the **canonical numbered anti-slop register** (reconcile Design Spec §1 + ADR-008 into one
  set) with the **per-rule enforcement-tier table** (typed-primitive | lint | visual-regression | review) +
  the change each lands in (the table in `design.md`).
- [x] 2.2 Stand up the **eslint flat-config baseline** (repo has none) + the lint-tier rules that fail CI:
  **no-raw-color** (hex/rgb/hsl literals + arbitrary `*-[#..]` outside `@theme`), **no-glow** (`shadow-*`
  except halo/overlay tokens), **no-oversized-type** (arbitrary/off-scale `text-[..]`), **no-mono-everything**
  (`font-mono` outside an allowlisted machine-truth path), **green-discipline** (green refs outside the four
  role-door defs), **no-emoji/no-unicode-glyph** (icons are Lucide — add `lucide-react`; the wrapper component
  is change 3), no hand-rolled CSS classes. Include the **table-stakes React rules**:
  `eslint-plugin-react-hooks` (rules-of-hooks + exhaustive-deps) and `eslint-plugin-jsx-a11y` (axe/RTL is
  change 3).
- [x] 2.3 Scaffold the **four-layer folder skeleton** (`view/ hooks/ domain/ gateway/`) + the `tsconfig`/`vite`
  **path aliases** for them + `dependency-cruiser` (and/or `eslint-plugin-boundaries`) rules: `domain` ⊀
  react/`@tanstack`/`gateway`; `view` → domain *types* only; `gateway` sole `@orc/protocol`-value importer.
- [x] 2.4 **Negative-fixture tests** proving the layer gate is live (assert it FAILS on `domain/`→`react` and
  `view/`→`gateway`), plus legal seed imports that pass.
- [x] 2.5 Ship the **`cva` variant vocabulary** as typed pure config (add `class-variance-authority`): the
  tone map (status-color-on-tint only — **no saturated fill, no green tone**) + the surface-elevation step
  scale. No React components.

## 3. Integrate + keep the repo green

- [x] 3.1 Bring the Phase-0 walking skeleton (`StreamedPane`/`App`) into compliance — reference semantic
  tokens, **replace the `●` unicode glyph** (StreamedPane) with a Lucide icon / allowed treatment, pass the
  new lint — pending its replacement in changes (2)/(4). No placeholder token or lint violation survives
  anywhere; the `data-testid` selectors the walking-skeleton e2e depends on are preserved (only `className`s
  change — no MODIFIED walking-skeleton spec needed, its contract is behavioral).
- [x] 3.2 Wire CI gates: `types → lint (anti-slop) → dep-cruiser (negative fixtures) → token-parity → perf
  budget`. (Storybook/visual-regression/axe/RTL arrive in change 3.)

## 4. Validate

- [x] 4.1 `openspec validate add-design-system-foundation --strict` — resolve every issue.
- [x] 4.2 `pnpm -r build` + `pnpm -r lint` (the new eslint + dep-cruiser) green; the token-parity + negative-
  fixture tests pass; `tsc --noEmit` clean; the `no-v1-survivors` gate green.

## Out of scope (homed — do NOT build here)

- Storybook + visual-regression + `tailwind-merge`/`cn()` + ALL components/primitives → **change (3)**.
- Domain maps binding wire enums → these tokens (`satisfies Record<Enum, Token>`) → **change (2)**.
- The Fantastical `ChromeLabel` brand + relabel map → **change (2)** (gateway).
- Light theme (second palette + swap) → **Phase 8**.
