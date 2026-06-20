// The shared text-entry box styling for the FormField family (`TextInput`,
// `TextArea`, `MoneyInput`) — typed pure cva config (NO React). One definition
// (DRY): a raised surface with a hairline seam that turns to the `status-blocked`
// role on `invalid` (the precise role-door, never an inline red).

import { cva } from "class-variance-authority";

export const fieldBox = cva(
  "w-full rounded-input border bg-surface-raised px-3 py-2 text-ui text-ink " +
    "placeholder:text-ink-quaternary outline-none transition-colors " +
    "focus:ring-2 focus:ring-ring-focus",
  {
    variants: {
      invalid: {
        true: "border-status-blocked",
        false: "border-seam-strong focus:border-seam-strongest",
      },
      disabled: {
        true: "cursor-not-allowed opacity-40",
        false: "",
      },
    },
    defaultVariants: { invalid: false, disabled: false },
  },
);
