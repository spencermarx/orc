// `MoneyInput` — a numeric currency field (workspace/project caps). Behavior via
// React-Aria `useNumberField` + `useNumberFieldState` (parsing, stepping, locale
// formatting). The "$" is a quiet mono adornment; the value is a plain number.
// Validation STATE arrives as props; no validation logic in the View (P5-R9).
// Drivable by `{value, onChange, invalid, error, disabled}`.

import { useRef } from "react";
import { useLocale, useNumberField } from "react-aria";
import { useNumberFieldState } from "react-stately";

import { cn } from "../cn";
import { fieldBox } from "../variants";
import { Field, type FieldControlProps } from "./Field";

export type MoneyInputProps = FieldControlProps<number> & {
  readonly label?: string;
  readonly hint?: string;
  readonly min?: number;
  readonly max?: number;
  readonly className?: string;
};

export function MoneyInput({
  value,
  onChange,
  label,
  hint,
  error,
  invalid = false,
  disabled = false,
  min = 0,
  max,
  className,
}: MoneyInputProps) {
  const { locale } = useLocale();
  const state = useNumberFieldState({
    value,
    onChange,
    minValue: min,
    maxValue: max,
    isDisabled: disabled,
    locale,
    formatOptions: { style: "decimal", minimumFractionDigits: 0, maximumFractionDigits: 2 },
  });
  const ref = useRef<HTMLInputElement>(null);
  const { labelProps, groupProps, inputProps, descriptionProps, errorMessageProps } = useNumberField(
    {
      label,
      description: hint,
      errorMessage: error,
      isInvalid: invalid,
      isDisabled: disabled,
      minValue: min,
      maxValue: max,
    },
    state,
    ref,
  );
  return (
    <Field
      label={label}
      hint={hint}
      error={error}
      invalid={invalid}
      labelProps={labelProps}
      descriptionProps={descriptionProps}
      errorMessageProps={errorMessageProps}
      className={className}
    >
      <div
        {...groupProps}
        className={cn(
          fieldBox({ invalid, disabled }),
          "flex items-center gap-1 font-mono focus-within:ring-2 focus-within:ring-ring-focus",
        )}
      >
        <span aria-hidden className="text-ink-tertiary">
          $
        </span>
        <input {...inputProps} ref={ref} className="w-full bg-transparent text-ink outline-none" />
      </div>
    </Field>
  );
}
