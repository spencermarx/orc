// `Slider` — a single-thumb range control (the alert-threshold %). Behavior via
// React-Aria `useSlider`/`useSliderThumb` + `useSliderState`. The filled portion is
// green through the `primary-action` ROLE-DOOR (never an inline green). The fill
// width is an inline geometry style (a percentage), not a color — green-discipline
// is unaffected.
//
// FOUNDATION ADMISSION (P5-R2): a member of the FormField family, not a per-control
// headcount call. A single-thumb range is an externally-pinned, zero-variance
// standard control (the WAI-ARIA slider pattern via `useSlider`); it shares the
// family's value/`useForm` seam, so it is admitted with the family even though its
// only named surface today is Settings·Usage's alert-threshold. Forking it to that
// surface would duplicate the family seam — the divergence the foundation prevents.

import { useRef } from "react";
import { useFocusRing, useNumberFormatter, useSlider, useSliderThumb, VisuallyHidden } from "react-aria";
import type { SliderState } from "react-stately";
import { useSliderState } from "react-stately";

import { cn } from "../cn";
import type { FieldValueProps } from "./Field";

// Extends the VALUE half of the family contract only (`FieldValueProps<number>`):
// the type makes NO inline-error claim, because a range surfaces validation at the
// FORM level (out-of-range values are clamped by React-Aria, never rejected inline).
// This keeps the type honest — no `invalid`/`error` prop the control would ignore —
// while `useForm` still drives it by spreading `value`/`onChange`/`disabled`.
export type SliderProps = FieldValueProps<number> & {
  /** Accessible name (Mode B — announced, not a visible `<label>`). */
  readonly ariaLabel: string;
  readonly min?: number;
  readonly max?: number;
  readonly step?: number;
  /** A short unit appended to the live value readout (e.g. `%`). */
  readonly suffix?: string;
  readonly className?: string;
};

function SliderThumb({
  state,
  trackRef,
}: {
  state: SliderState;
  trackRef: React.RefObject<HTMLDivElement | null>;
}) {
  const inputRef = useRef<HTMLInputElement>(null);
  const { thumbProps, inputProps } = useSliderThumb({ index: 0, trackRef, inputRef }, state);
  const { isFocusVisible, focusProps } = useFocusRing();
  return (
    <div
      {...thumbProps}
      // `top-1/2` anchors the thumb on the track's centerline; its horizontal
      // position + the `translate(-50%, -50%)` centering come from `thumbProps.style`
      // (the React-Aria contract) — so no Tailwind `translate-*` here (those emit the
      // separate `translate` property in v4 and would double-apply with that inline
      // transform, shoving the thumb off-center).
      className={cn(
        "top-1/2 h-[14px] w-[14px] rounded-full bg-ink",
        isFocusVisible && "ring-2 ring-ring-focus",
      )}
    >
      <VisuallyHidden>
        <input {...inputProps} {...focusProps} ref={inputRef} />
      </VisuallyHidden>
    </div>
  );
}

export function Slider({
  value,
  onChange,
  ariaLabel,
  min = 0,
  max = 100,
  step = 1,
  disabled = false,
  suffix = "",
  className,
}: SliderProps) {
  const trackRef = useRef<HTMLDivElement>(null);
  const numberFormatter = useNumberFormatter();
  const state = useSliderState({
    numberFormatter,
    value: [value],
    onChange: (values) => onChange(values[0]!),
    minValue: min,
    maxValue: max,
    step,
    isDisabled: disabled,
  });
  const { groupProps, trackProps, outputProps } = useSlider(
    { "aria-label": ariaLabel, isDisabled: disabled },
    state,
    trackRef,
  );
  const pct = state.getThumbPercent(0) * 100;
  return (
    <div {...groupProps} className={cn("flex w-[150px] items-center gap-2.5", disabled && "opacity-40", className)}>
      <div {...trackProps} ref={trackRef} className="relative h-[5px] flex-1 rounded-full bg-seam-strong">
        <div
          className="absolute inset-y-0 left-0 rounded-full bg-primary-action"
          style={{ width: `${pct}%` }}
        />
        <SliderThumb state={state} trackRef={trackRef} />
      </div>
      <output {...outputProps} className="w-8 text-right font-mono text-ui text-ink">
        {value}
        {suffix}
      </output>
    </div>
  );
}
