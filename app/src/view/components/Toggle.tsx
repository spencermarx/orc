// `Toggle` — a binary switch (React-Aria `useSwitch` + `useToggleState`). The "on"
// track/thumb green is reached through the `primary-action` ROLE-DOOR (never an
// inline green), so green-discipline holds.

import { useRef } from "react";
import { useFocusRing, useSwitch, VisuallyHidden } from "react-aria";
import { useToggleState } from "react-stately";

import { cn } from "../cn";

// The documented FormField switch exception (P5-R9): a switch is `checked: boolean`,
// not the family's `value`/`onChange<T>` + `invalid`/`error` shape — error state is
// meaningless for a binary toggle. So `ToggleProps` does NOT extend
// `FieldControlProps`; `useForm` adapts the boolean switch case directly.
export type ToggleProps = {
  readonly checked: boolean;
  readonly onChange: (checked: boolean) => void;
  /** Accessible name (Mode B — announced, not a visible `<label>`). */
  readonly ariaLabel: string;
  readonly disabled?: boolean;
  readonly className?: string;
};

export function Toggle({ checked, onChange, ariaLabel, disabled = false, className }: ToggleProps) {
  const state = useToggleState({ isSelected: checked, onChange, isDisabled: disabled });
  const ref = useRef<HTMLInputElement>(null);
  const { inputProps } = useSwitch({ "aria-label": ariaLabel, isSelected: checked, isDisabled: disabled }, state, ref);
  const { isFocusVisible, focusProps } = useFocusRing();
  return (
    <label className={cn("inline-flex items-center", disabled ? "cursor-not-allowed opacity-40" : "cursor-pointer", className)}>
      <VisuallyHidden>
        <input {...inputProps} {...focusProps} ref={ref} />
      </VisuallyHidden>
      <span
        className={cn(
          "relative h-[23px] w-10 rounded-full border transition-colors",
          checked ? "border-primary-action bg-primary-action/20" : "border-seam-strong bg-surface-raised",
          isFocusVisible && "ring-2 ring-ring-focus",
        )}
      >
        <span
          className={cn(
            "absolute top-[2px] h-[17px] w-[17px] rounded-full transition-all",
            checked ? "left-[20px] bg-primary-action" : "left-[2px] bg-ink-quaternary",
          )}
        />
      </span>
    </label>
  );
}
