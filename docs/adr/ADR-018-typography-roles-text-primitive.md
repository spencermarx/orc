# ADR-018: Centralized typography — `@theme` type-role tokens + a `Text` primitive

- **Status:** **Accepted**
- **Source of truth:** [`frontend-view-primitives`](../../openspec/specs/frontend-view-primitives/spec.md) (Phase 4, change 3a — the View layer) + [`design-tokens`](../../openspec/specs/design-tokens/spec.md) (the `--text-*` scale)
- **Supplements:** [ADR-016](ADR-016-two-tier-design-tokens.md) (two-tier tokens), [ADR-008](ADR-008-anti-slop-typed-primitives.md) (typed primitives), [ADR-012](ADR-012-layered-react-storybook-first.md) (layered + Storybook-first)

## Context
The compressed dev-tool hierarchy (Design Spec §3 — "hierarchy by **weight + color**, not size") was, in
the first 3a cut, assembled as **loose utilities re-typed at every call site**: `text-eyebrow uppercase
text-ink-tertiary` here, maybe a forgotten `uppercase` there. Two failures followed. (1) **Drift** — the
role's full treatment (size + case + color + weight) was nowhere authoritative, so call sites diverged.
(2) **A silent, systemic bug** — `tailwind-merge` does not know the project's custom `--text-*` tokens are
*font-sizes*, so when a size class met a `text-{color}` inside `cn()`, merge treated them as one
conflicting group and **dropped the size**; every composed element fell back to the browser's **16px**
default. The whole UI rendered ~40% oversized, and no test caught it because the utilities *existed* — they
were merged away at runtime.

## Decision
Establish typography as **two layers, one home each**, and consume it through a single primitive:

- **Scale → `@theme --text-*` tokens.** Each role token carries its full scale via Tailwind v4 paired
  modifiers (`--text-{role}--font-weight` / `--letter-spacing` / `--line-height`), so weight + tracking +
  leading are baked into the role, not left to defaults. The numeric scale stays parity-gated against the
  Design Spec (token-parity); a light theme remains an additive role remap (ADR-016).
- **Semantic roles → a `Text` primitive.** One `cva` binds each `variant` (eyebrow / cardTitle / decision /
  metric / body / meta / phase / chip / term / …) to its scale token **plus** the parts CSS `@theme` can't
  express: text-transform, default ink color, and (via `as`) the semantic element. A `treatment` prop
  overrides color with any `ColorRole`. **Components render `<Text variant="eyebrow">`, never raw text
  utilities** — the role is applied and tested in exactly one place, so it cannot drift.
- **`cn()` registers the custom font-size tokens with `tailwind-merge`** (`extendTailwindMerge`), keeping
  size and color in separate merge groups so a size class can never be dropped again.

## Realization
Landed as the typography pass over **3a (`frontend-view-primitives`)**: the paired `--text-*` role tokens
(+ `--text-chip`/`--text-phase`), the `cn()` font-size registration, and the `Text` primitive, with every
content-text site (MetricCell, InboxRow, LifecycleRail, TurnEntry, CommandTrigger, TerminalStream,
StatusChip, Composer) migrated to `<Text variant>`. Guards: a `cn()` regression test (size survives a
color), a `Text` test (role applies + `treatment` overrides), `token-parity` (the scale), and the
Storybook visual-regression baselines (the rendered hierarchy, incl. a `Text` "Scale" story that is the
system's living record). Controls (`Button`) keep their own size since they are not content text.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
