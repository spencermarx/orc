// `TextInput` — a single-line text field. Behavior via React-Aria `useTextField`
// (label/description/error wiring, aria-describedby); validation STATE arrives as
// props (`invalid`/`error`), validation LOGIC does not live here (P5-R9). Drivable
// by the `{value, onChange, invalid, error, disabled}` shape the `useForm` hook
// will pass, so it wires later without reshaping.

import { useRef } from "react";
import { useTextField } from "react-aria";

import { cn } from "../cn";
import { fieldBox } from "../variants";
import { Field, type FieldControlProps } from "./Field";

export type TextInputProps = FieldControlProps<string> & {
  readonly label?: string;
  readonly hint?: string;
  readonly placeholder?: string;
  /** The native input type (text-like). */
  readonly type?: "text" | "email" | "url" | "search" | "tel";
  readonly className?: string;
};

export function TextInput({
  value,
  onChange,
  label,
  hint,
  error,
  invalid = false,
  disabled = false,
  placeholder,
  type = "text",
  className,
}: TextInputProps) {
  const ref = useRef<HTMLInputElement>(null);
  const { labelProps, inputProps, descriptionProps, errorMessageProps } = useTextField(
    {
      label,
      value,
      onChange,
      type,
      placeholder,
      description: hint,
      errorMessage: error,
      isInvalid: invalid,
      isDisabled: disabled,
    },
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
      <input {...inputProps} ref={ref} className={cn(fieldBox({ invalid, disabled }))} />
    </Field>
  );
}
