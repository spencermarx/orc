// The base button — behavior via **React Aria**'s `useButton` (unstyled hook), so
// focus/press/keyboard semantics are correct with zero imposed DOM/CSS (Radix's
// markup + data-attr styling would fight the seams-not-borders token purity). It
// renders a real `<button>`; the variant axis is the token-pure surface/seam tone,
// never a saturated fill. Presentational + props-only — the press handler is the
// caller's.

import { useRef, type ReactNode } from "react";
import { useButton, type AriaButtonProps } from "react-aria";
import { cva, type VariantProps } from "class-variance-authority";

import { cn } from "../cn";

// Buttons separate by elevation + seam (no saturated fill, no glow). `primary`
// is the single green role-door action (`primary-action`) — the only place a
// button may be green, and it is reached structurally, not via a color prop.
const button = cva(
  "inline-flex items-center justify-center gap-1.5 rounded-control border px-2.5 py-1 text-ui font-medium leading-none " +
    "transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring-focus disabled:opacity-40",
  {
    variants: {
      tone: {
        // Separate by elevation + a hairline seam (ref `.btn` has a stroke border).
        neutral: "border-seam-strong bg-surface-control text-ink-secondary hover:text-ink hover:border-seam-strongest",
        quiet: "border-transparent bg-transparent text-ink-secondary hover:text-ink",
        danger: "border-seam-strong bg-surface-control text-status-blocked hover:border-status-blocked/40",
        // The single green role-door action — green edge + ink (ref `.action`).
        primary: "border-primary-action/40 bg-surface-control text-primary-action hover:border-primary-action",
      },
    },
    defaultVariants: { tone: "neutral" },
  },
);

/** The button surface vocabulary — reused by native `<button type="submit">` form arms. */
export { button as buttonVariants };

export type ButtonTone = NonNullable<VariantProps<typeof button>["tone"]>;

export type ButtonProps = AriaButtonProps & {
  tone?: ButtonTone;
  className?: string;
  children: ReactNode;
};

export function Button({ tone, className, children, ...aria }: ButtonProps) {
  const ref = useRef<HTMLButtonElement>(null);
  const { buttonProps } = useButton(aria, ref);
  return (
    <button {...buttonProps} ref={ref} className={cn(button({ tone }), className)}>
      {children}
    </button>
  );
}
