// `RadioRow` — an inline two-option radio row (the ask/auto, Dark/Light, Standard/
// Fantastical choices). Unlike `SegmentedControl` (a pill track), it renders the
// classic radio-dot + label affordance. Behavior via React-Aria `useRadioGroup`/
// `useRadio` + `useRadioGroupState`. The selected dot is green via the
// `primary-action` ROLE-DOOR (never an inline green). State + validation arrive as
// props (P5-R9); drivable by `{value, onChange, invalid, error, disabled}`.

import { createContext, useContext, useRef } from "react";
import { useFocusRing, useRadio, useRadioGroup, VisuallyHidden } from "react-aria";
import type { RadioGroupState } from "react-stately";
import { useRadioGroupState } from "react-stately";

import { cn } from "../cn";
import { Field, type FieldControlProps } from "./Field";

export type RadioRowOption<T extends string = string> = {
  readonly value: T;
  readonly label: string;
};

export type RadioRowProps<T extends string = string> = FieldControlProps<T> & {
  readonly options: readonly RadioRowOption<T>[];
  /** Accessible name for the radiogroup (Mode B — announced, not a visible `<label>`). */
  readonly ariaLabel: string;
  readonly className?: string;
};

const RadioRowContext = createContext<RadioGroupState | null>(null);

function RadioDot({ option }: { option: RadioRowOption }) {
  const state = useContext(RadioRowContext);
  if (!state) throw new Error("RadioDot must render inside a RadioRow");
  const ref = useRef<HTMLInputElement>(null);
  const { inputProps, isSelected, isDisabled } = useRadio(
    { value: option.value, children: option.label },
    state,
    ref,
  );
  const { isFocusVisible, focusProps } = useFocusRing();
  return (
    <label
      className={cn(
        "inline-flex items-center gap-1.5 text-ui",
        isSelected ? "font-medium text-ink" : "text-ink-tertiary",
        isDisabled ? "cursor-not-allowed opacity-40" : "cursor-pointer",
      )}
    >
      <VisuallyHidden>
        <input {...inputProps} {...focusProps} ref={ref} />
      </VisuallyHidden>
      <span
        className={cn(
          "h-[13px] w-[13px] rounded-full",
          isSelected ? "border-[4px] border-primary-action" : "border-[1.5px] border-seam-strong",
          isFocusVisible && "ring-2 ring-ring-focus",
        )}
      />
      {option.label}
    </label>
  );
}

export function RadioRow<T extends string = string>({
  options,
  value,
  onChange,
  ariaLabel,
  invalid = false,
  error,
  disabled = false,
  className,
}: RadioRowProps<T>) {
  const state = useRadioGroupState({
    value,
    onChange: (next) => onChange(next as T),
    isDisabled: disabled,
    isInvalid: invalid,
  });
  const { radioGroupProps, errorMessageProps } = useRadioGroup(
    { "aria-label": ariaLabel, isDisabled: disabled, isInvalid: invalid, errorMessage: error },
    state,
  );
  // Compose `Field` for the error wrapper (one definition across the family — DRY).
  // The radiogroup is labelled by its own `aria-label` (the React-Aria hook), so no
  // `label`/`labelProps` flow to `Field`; only the error treatment is shared.
  return (
    <Field invalid={invalid} error={error} errorMessageProps={errorMessageProps} className={className}>
      <div {...radioGroupProps} className="flex items-center gap-3.5">
        <RadioRowContext.Provider value={state}>
          {options.map((option) => (
            <RadioDot key={option.value} option={option} />
          ))}
        </RadioRowContext.Provider>
      </div>
    </Field>
  );
}
