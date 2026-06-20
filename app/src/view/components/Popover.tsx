// `Popover` — a NON-MODAL transient overlay anchored to a trigger (the bead picker,
// the Appearance label-map, the project-card autonomy menus, the Inbox scope
// filter). Unlike `Modal` it never traps focus or dims the page: it dismisses on an
// outside click / `Esc` and never sits open obscuring content.
//
// Behavior via `usePopover` + `useOverlayTrigger` (react-aria) +
// `useOverlayTriggerState` (react-stately). Positioning (the `placement` prop) is
// React-Aria's; the primitive holds no layout math. Uncontrolled by default; a
// surface MAY drive it with `isOpen`/`onOpenChange`.

import { useRef, type ReactNode } from "react";
import { DismissButton, Overlay, useButton, useOverlayTrigger, usePopover } from "react-aria";
import type { Placement } from "react-aria";
import type { OverlayTriggerState } from "react-stately";
import { useOverlayTriggerState } from "react-stately";

import { cn } from "../cn";

export type PopoverPlacement = Placement;

export type PopoverProps = {
  /**
   * The trigger's content. It is rendered INSIDE the real `<button>` that receives
   * `buttonProps` + `triggerClassName` — so style the trigger via `triggerClassName`
   * (which lands on the focusable button), NOT by decorating `trigger`'s own child:
   * the keyboard focus ring must land on the focusable element. Passing an
   * already-styled element as `trigger` puts the visual treatment on a non-focusable
   * node and the ring appears on the wrong box.
   *
   * TODO(phase-5 change ≥2): when the second consumer lands, convert `trigger` to a
   * render-prop `(triggerProps: AriaButtonProps) => ReactNode` so each consumer
   * composes its own button via `useButton(triggerProps, ref)` and the primitive
   * stays fully presentation-agnostic. Deferred per the round-1 review synthesis
   * (document now, refactor at the second consumer).
   */
  readonly trigger: ReactNode;
  /** The popover body. */
  readonly children: ReactNode;
  /** Accessible name for the trigger button. */
  readonly label: string;
  /** Anchor side relative to the trigger (default `bottom`). */
  readonly placement?: PopoverPlacement;
  /**
   * Controlled open state. OMIT for uncontrolled (the popover self-manages — e.g. the
   * bead picker). `Modal` is controlled-only by contract; `Popover` supports both
   * because its consumers split between surface-driven and self-managed menus.
   */
  readonly isOpen?: boolean;
  readonly onOpenChange?: (isOpen: boolean) => void;
  /** Classes for the focusable trigger button + the popover surface respectively. */
  readonly triggerClassName?: string;
  readonly className?: string;
};

const PANEL =
  "z-50 min-w-[10rem] rounded-panel border border-seam-strong bg-surface-raised p-1 shadow-overlay outline-none";

function PopoverSurface({
  state,
  triggerRef,
  placement,
  overlayProps,
  className,
  children,
}: {
  state: OverlayTriggerState;
  triggerRef: React.RefObject<HTMLButtonElement | null>;
  placement: PopoverPlacement;
  overlayProps: React.HTMLAttributes<HTMLElement>;
  className?: string;
  children: ReactNode;
}) {
  const popoverRef = useRef<HTMLDivElement>(null);
  // `isNonModal` keeps the page interactive — the popover never obscures content.
  const { popoverProps } = usePopover(
    { popoverRef, triggerRef, placement, offset: 6, isNonModal: true },
    state,
  );
  return (
    <Overlay>
      <div {...popoverProps} ref={popoverRef} className={cn(PANEL, className)}>
        {/* Leading + trailing visually-hidden DismissButton sentinels: a screen-reader
            user who tabs PAST the content (in either direction) hits a "Dismiss" and
            closes the popover, since a non-modal popover does not trap focus. (The
            `Modal` needs only a single trailing sentinel because it DOES trap focus.) */}
        <DismissButton onDismiss={state.close} />
        <div {...overlayProps}>{children}</div>
        <DismissButton onDismiss={state.close} />
      </div>
    </Overlay>
  );
}

export function Popover({
  trigger,
  children,
  label,
  placement = "bottom",
  isOpen,
  onOpenChange,
  triggerClassName,
  className,
}: PopoverProps) {
  const state = useOverlayTriggerState({ isOpen, onOpenChange });
  const triggerRef = useRef<HTMLButtonElement>(null);
  const { triggerProps, overlayProps } = useOverlayTrigger({ type: "dialog" }, state, triggerRef);
  const { buttonProps } = useButton({ ...triggerProps, "aria-label": label }, triggerRef);
  return (
    <>
      <button {...buttonProps} ref={triggerRef} className={triggerClassName}>
        {trigger}
      </button>
      {state.isOpen && (
        <PopoverSurface
          state={state}
          triggerRef={triggerRef}
          placement={placement}
          overlayProps={overlayProps}
          className={className}
        >
          {children}
        </PopoverSurface>
      )}
    </>
  );
}
