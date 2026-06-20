// `Field` — the shared label/hint/error wrapper for the FormField family. It is
// PURELY PRESENTATIONAL: it renders the label, the optional hint, and (when
// `invalid`) the error message FROM PROPS — it holds no validation logic and no
// form state (P5-R9). The validators live in `domain/`; the form state + submit
// orchestration live in the `hooks/` `useForm` pattern (born with New-goal,
// change 4). The family's controls drive `Field` with the React-Aria field slot
// props (`labelProps`/`descriptionProps`/`errorMessageProps`) so the wiring
// (`htmlFor`, `aria-describedby`) stays correct.
//
// TWO COMPOSITION MODES (the React-Aria hook surface forces the asymmetry — name it
// here so a future `CheckboxGroup`/`ListBox` author doesn't have to infer the rule):
//
//   • Mode A — Field owns labelling. The control's labelling comes from a
//     `<label htmlFor>` element, so it passes a VISIBLE `label` + `labelProps` to
//     Field (`useTextField`/`useNumberField` → TextInput, TextArea, MoneyInput).
//   • Mode B — the control owns its labelling. A radiogroup/switch/slider is named by
//     its own `aria-label` from the React-Aria hook (`useRadioGroup`/`useSwitch`/
//     `useSlider`), so it takes an `ariaLabel` prop (NOT `label` — the prop name
//     itself carries the visible-vs-announced distinction) and composes Field for the
//     ERROR slot ONLY (no `label`/`labelProps` flow in — RadioRow). There is
//     intentionally NO empty-`<label>` fallback: an empty `<label htmlFor>` resolves
//     to no accessible name and would double-label against the control's own
//     `aria-label`; Mode-B consumers rely on that `aria-label`.

import type { HTMLAttributes, LabelHTMLAttributes, ReactNode } from "react";

import { cn } from "../cn";
import { Text } from "./Text";

/**
 * The value/edit half of the family contract — what EVERY FormField control accepts
 * so the `hooks/` `useForm` pattern (change 4) drives any of them by spreading one
 * shape (P5-R9). It carries NO error-rendering claim, so controls that surface
 * validation at the form level rather than inline (e.g. `Slider` — values are
 * clamped, not rejected) extend THIS and their types stay honest (no `invalid`/
 * `error` prop they silently ignore).
 */
export type FieldValueProps<T> = {
  /** The control's current value (controlled). */
  readonly value: T;
  /** Fires with the next value. */
  readonly onChange: (next: T) => void;
  readonly disabled?: boolean;
};

/**
 * The full control contract: the value half PLUS the inline-error half, for controls
 * that render a validation message themselves (`TextInput`/`TextArea`/`MoneyInput`/
 * `RadioRow`). One definition, four extenders — never re-declared per control.
 * (`Toggle` is the switch exception — `checked: boolean`, no error state; `Slider`
 * extends the narrower `FieldValueProps` — see their files.)
 */
export type FieldControlProps<T> = FieldValueProps<T> & {
  /** Render the invalid treatment + error message (from props; never derived). */
  readonly invalid?: boolean;
  /** The error message — rendered only when `invalid`. */
  readonly error?: string;
};

export type FieldProps = {
  /** The visible label (Mode A). Omit for Mode B — the control owns its `aria-label`. */
  readonly label?: string;
  /** A quiet helper line under the label. */
  readonly hint?: string;
  /** The error message — rendered only when `invalid`. */
  readonly error?: string;
  /** Whether to render the error treatment + message (from props; never derived). */
  readonly invalid?: boolean;
  /** React-Aria field slot props from the control's hook (correct aria wiring). */
  readonly labelProps?: LabelHTMLAttributes<HTMLLabelElement>;
  readonly descriptionProps?: HTMLAttributes<HTMLElement>;
  readonly errorMessageProps?: HTMLAttributes<HTMLElement>;
  /** The control itself. */
  readonly children: ReactNode;
  readonly className?: string;
};

export function Field({
  label,
  hint,
  error,
  invalid = false,
  labelProps,
  descriptionProps,
  errorMessageProps,
  children,
  className,
}: FieldProps) {
  return (
    <div className={cn("flex flex-col gap-1.5", className)}>
      {label && (
        // Spread `labelProps` BEFORE `className` so the React-Aria slot props never
        // clobber our class, and merge any future `labelProps.className`.
        <Text as="label" variant="body" {...labelProps} className={cn("font-medium text-ink", labelProps?.className)}>
          {label}
        </Text>
      )}
      {children}
      {hint && !invalid && (
        <Text as="p" variant="meta" {...descriptionProps}>
          {hint}
        </Text>
      )}
      {invalid && error && (
        <Text as="p" variant="meta" treatment="status-blocked" {...errorMessageProps}>
          {error}
        </Text>
      )}
    </div>
  );
}
