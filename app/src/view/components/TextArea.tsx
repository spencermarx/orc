// `TextArea` — a multi-line text field. Same contract as `TextInput`: React-Aria
// `useTextField` (with `inputElementType: "textarea"`) for field wiring, validation
// STATE from props, no validation logic in the View (P5-R9).

import { useRef } from "react";
import { useTextField } from "react-aria";

import { cn } from "../cn";
import { fieldBox } from "../variants";
import { Field, type FieldControlProps } from "./Field";

export type TextAreaProps = FieldControlProps<string> & {
  readonly label?: string;
  readonly hint?: string;
  readonly placeholder?: string;
  readonly rows?: number;
  readonly className?: string;
};

export function TextArea({
  value,
  onChange,
  label,
  hint,
  error,
  invalid = false,
  disabled = false,
  placeholder,
  rows = 4,
  className,
}: TextAreaProps) {
  const ref = useRef<HTMLTextAreaElement>(null);
  const { labelProps, inputProps, descriptionProps, errorMessageProps } = useTextField(
    {
      inputElementType: "textarea",
      label,
      value,
      onChange,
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
      <textarea {...inputProps} ref={ref} rows={rows} className={cn(fieldBox({ invalid, disabled }), "resize-none")} />
    </Field>
  );
}
