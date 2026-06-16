// `Text` — THE typography primitive and the single place a semantic type role is
// defined. This is the centralization layer: the raw scale (size/weight/tracking/
// leading) lives in the `@theme --text-*` tokens; `Text` binds each role to its
// scale token PLUS the parts CSS `@theme` can't express — text-transform, the
// default ink color, and the right semantic element. Components render
// `<Text variant="eyebrow">`, never a hand-assembled `text-eyebrow uppercase
// text-ink-tertiary`, so the hierarchy can't drift and the size class can't be
// dropped (the role is applied + tested in exactly one place).
//
// Override the default color with a precise `treatment` (any `ColorRole`, incl.
// the ink ramp); `cn()` keeps size and color in separate merge groups so the size
// always survives. Polymorphic via `as` for correct semantics.

import type { ElementType, HTMLAttributes } from "react";
import { cva, type VariantProps } from "class-variance-authority";

import { cn } from "../cn";
import { roleClasses } from "../roles";
import type { Treatment } from "../../domain";

// The role table — the typographic hierarchy in one legible place. Each entry =
// the `--text-*` scale token + case + default color. Hierarchy is weight + color
// (baked in the token + here), never ad-hoc size inflation.
const text = cva("", {
  variants: {
    variant: {
      // Titles — the one focal element per region (full ink).
      screenTitle: "text-screen-title text-ink",
      cardTitle: "text-card-title text-ink",
      goalTitle: "text-goal-title font-mono text-ink",
      decision: "text-decision text-ink",
      // Hero stat number.
      metric: "text-metric text-ink",
      // Body / UI copy.
      body: "text-ui text-ink",
      // Quiet metadata / captions.
      meta: "text-meta text-ink-tertiary",
      // Uppercase section micro-label — quiet via tertiary color, not weight.
      eyebrow: "text-eyebrow uppercase text-ink-tertiary",
      // Lifecycle-rail phase label.
      phase: "text-phase text-ink-tertiary",
      // Status-badge label — color comes from the chip tone, so no default here.
      chip: "text-chip",
      // Terminal / streamed machine text.
      term: "text-term font-mono text-ink-secondary",
    },
  },
  defaultVariants: { variant: "body" },
});

export type TextVariant = NonNullable<VariantProps<typeof text>["variant"]>;

export type TextProps = {
  variant?: TextVariant;
  /** The rendered element — defaults to `<span>`; pass `as="h2"`, `as="p"`, etc. */
  as?: ElementType;
  /** Override the role's default color with a precise `ColorRole` (incl. the inks). */
  treatment?: Treatment;
  /** Truncate to one line with an ellipsis. */
  truncate?: boolean;
} & HTMLAttributes<HTMLElement>;

export function Text({
  variant,
  as: As = "span",
  treatment,
  truncate,
  className,
  children,
  ...rest
}: TextProps) {
  return (
    <As
      className={cn(
        text({ variant }),
        treatment && roleClasses(treatment).text,
        truncate && "truncate",
        className,
      )}
      {...rest}
    >
      {children}
    </As>
  );
}
