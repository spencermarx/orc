// `SegmentedControl` — a VALUE-swap control (React-Aria `radiogroup`). Picking a
// segment selects a *value* (Engineer|Reviewer|Split, Draft/Extend/Critique,
// Bento⇄Graph) — it does NOT swap a panel. That is `Tabs`, a DISTINCT primitive
// (P5-R11): the two share the `segmented*` cva visuals but never the React-Aria
// base or the a11y role. Merging them to "match pixels" would break keyboard
// semantics — so they stay two components.
//
// Behavior via `useRadioGroup`/`useRadio` (react-aria) + `useRadioGroupState`
// (react-stately); presentational + props-only. Controlled: `value` + `onChange`.

import { createContext, useContext, useRef } from "react";
import { useFocusRing, useRadio, useRadioGroup, VisuallyHidden } from "react-aria";
import type { RadioGroupState } from "react-stately";
import { useRadioGroupState } from "react-stately";

import { cn } from "../cn";
import { segmentedFocusRing, segmentedItem, segmentedTrack, type SegmentedSize } from "../variants";

/** One selectable segment — a typed `value` and its visible `label`. */
export type SegmentedOption<T extends string = string> = {
  readonly value: T;
  readonly label: string;
};

export type SegmentedControlProps<T extends string = string> = {
  /** The selectable values, left→right. */
  readonly options: readonly SegmentedOption<T>[];
  /** The currently selected value (controlled). */
  readonly value: T;
  /** Fires with the newly selected value. */
  readonly onChange: (value: T) => void;
  /** Accessible group name (the `radiogroup` label). */
  readonly label: string;
  readonly size?: SegmentedSize;
  readonly disabled?: boolean;
  readonly className?: string;
};

// The radiogroup state flows to each segment through context (the React-Aria
// pattern) — never a value prop drilled per child.
const SegmentedStateContext = createContext<RadioGroupState | null>(null);

function Segment({ option, size }: { option: SegmentedOption; size: SegmentedSize }) {
  const state = useContext(SegmentedStateContext);
  if (!state) throw new Error("Segment must render inside a SegmentedControl");
  const ref = useRef<HTMLInputElement>(null);
  const { inputProps, isSelected, isDisabled } = useRadio(
    { value: option.value, "aria-label": option.label, children: option.label },
    state,
    ref,
  );
  const { isFocusVisible, focusProps } = useFocusRing();
  return (
    <label
      className={cn(
        segmentedItem({ size, selected: isSelected, disabled: isDisabled }),
        isFocusVisible && segmentedFocusRing,
      )}
    >
      <VisuallyHidden>
        <input {...inputProps} {...focusProps} ref={ref} />
      </VisuallyHidden>
      {option.label}
    </label>
  );
}

export function SegmentedControl<T extends string = string>({
  options,
  value,
  onChange,
  label,
  size = "md",
  disabled = false,
  className,
}: SegmentedControlProps<T>) {
  const state = useRadioGroupState({
    value,
    // React-Aria radiogroup carries `string`; the codomain is our typed `T` union.
    onChange: (next) => onChange(next as T),
    isDisabled: disabled,
  });
  const { radioGroupProps } = useRadioGroup({ "aria-label": label, isDisabled: disabled }, state);
  return (
    <div {...radioGroupProps} className={cn(segmentedTrack({ size }), className)}>
      <SegmentedStateContext.Provider value={state}>
        {options.map((option) => (
          <Segment key={option.value} option={option} size={size} />
        ))}
      </SegmentedStateContext.Provider>
    </div>
  );
}
