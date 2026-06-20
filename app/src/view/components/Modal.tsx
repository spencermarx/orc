// `Modal` — ONE component, TWO presentations (P5-R8 at the primitive level). The
// `presentation` prop selects the desktop centered dialog (dimmed/blurred scrim) or
// the mobile pull-up sheet (grabber). Both ride the React-Aria **overlay hooks**
// (`useModalOverlay` + `useDialog` + `Overlay` + `DismissButton`) — focus-trap,
// `Esc`/scrim dismiss, `role="dialog"`, and modal isolation via `ariaHideOutside`
// (NO `aria-modal` — deliberately omitted; see the inline note in `ModalDialog`).
//
// The primitive holds NO breakpoint logic: which presentation to show is the
// consuming surface's concern (`useViewport`), exactly like the deployed `Dock`
// `variant` pattern. It renders what it is told. Controlled via `isOpen`/`onClose`.

import { useRef, type ReactNode } from "react";
import { DismissButton, Overlay, useDialog, useModalOverlay } from "react-aria";
import type { OverlayTriggerState } from "react-stately";
import { useOverlayTriggerState } from "react-stately";
import { cva } from "class-variance-authority";

import { cn } from "../cn";
import { Text } from "./Text";

export type ModalPresentation = "dialog" | "sheet";

export type ModalProps = {
  /** Whether the overlay is mounted/open (controlled). */
  readonly isOpen: boolean;
  /** Fires when the overlay requests dismissal (Esc, scrim, or the close affordance). */
  readonly onClose: () => void;
  /**
   * Desktop centered dialog vs mobile pull-up sheet — the consuming surface chooses
   * (via `useViewport`). REQUIRED: there is no sensible default presentation, and a
   * cva with no `defaultVariants` would render neither layout if it were omitted, so
   * the contract is explicit rather than silently broken (illegal states unrepresentable).
   */
  readonly presentation: ModalPresentation;
  /** Accessible dialog title (rendered as the heading + wired to `aria-labelledby`). */
  readonly title?: string;
  readonly children: ReactNode;
  /** Optional footer slot (actions). */
  readonly footer?: ReactNode;
  /** Whether a scrim click / Esc dismisses (default true). */
  readonly isDismissable?: boolean;
  readonly className?: string;
};

// The scrim underlay — a centered dim+blur for the dialog, bottom-anchored for the
// sheet. The dim/blur references no role color (it is chrome, not status).
const underlay = cva("fixed inset-0 z-50 flex bg-black/60 backdrop-blur-[2px]", {
  variants: {
    presentation: {
      dialog: "items-center justify-center p-6",
      sheet: "items-end justify-stretch",
    },
  },
});

// The surface box — a token-pure panel with a hairline seam. The dialog is a
// centered rounded card; the sheet fills the width and rounds only its top edge,
// with a grabber rendered above the content.
const box = cva("relative flex max-h-full flex-col overflow-hidden bg-surface-panel outline-none", {
  variants: {
    presentation: {
      dialog: "w-full max-w-lg rounded-modal border border-seam-strong shadow-overlay",
      sheet: "w-full max-h-[85%] rounded-t-[20px] border-t border-seam-strong pt-2",
    },
  },
});

/** The inner dialog — `useDialog` gives it `role="dialog"` + the labelled heading. */
function ModalDialog({
  state,
  presentation,
  title,
  children,
  footer,
  isDismissable,
  className,
}: { state: OverlayTriggerState } & Omit<ModalProps, "isOpen" | "onClose">) {
  const overlayRef = useRef<HTMLDivElement>(null);
  const { modalProps, underlayProps } = useModalOverlay({ isDismissable }, state, overlayRef);

  const dialogRef = useRef<HTMLDivElement>(null);
  const { dialogProps, titleProps } = useDialog({}, dialogRef);

  return (
    <Overlay>
      <div {...underlayProps} className={underlay({ presentation })}>
        <div {...modalProps} ref={overlayRef} className={cn(box({ presentation }), className)}>
          {/* The pull-up grabber — the sheet's drag affordance (visual only). */}
          {presentation === "sheet" && (
            <div aria-hidden className="mx-auto mb-2 h-1 w-9 shrink-0 rounded-full bg-seam-strong" />
          )}
          {/* No manual `aria-modal`: React-Aria's `useModalOverlay` enforces
              modal-ness by hiding the rest of the tree (`ariaHideOutside` →
              `aria-hidden` on every outside subtree) + focus containment. It
              deliberately omits `aria-modal="true"` to dodge a known VoiceOver bug
              where that attribute suppresses content announcement — so we trust the
              hook rather than re-add the attribute it removed on purpose. */}
          <div {...dialogProps} ref={dialogRef} className="flex min-h-0 flex-col outline-none">
            {title && (
              <div className="border-b border-seam px-4 py-3">
                <Text as="h2" variant="cardTitle" {...titleProps}>
                  {title}
                </Text>
              </div>
            )}
            <div className="min-h-0 flex-1 overflow-auto px-4 py-3">{children}</div>
            {footer && (
              <div className="flex items-center justify-end gap-2 border-t border-seam px-4 py-3">
                {footer}
              </div>
            )}
          </div>
          {/* A trailing dismiss target keeps focus containment correct on close. */}
          <DismissButton onDismiss={state.close} />
        </div>
      </div>
    </Overlay>
  );
}

export function Modal({ isOpen, onClose, isDismissable = true, ...rest }: ModalProps) {
  // A controlled OverlayTriggerState bridges the surface's isOpen/onClose into the
  // shape the React-Aria overlay hooks consume.
  const state = useOverlayTriggerState({
    isOpen,
    onOpenChange: (open) => {
      if (!open) onClose();
    },
  });
  if (!state.isOpen) return null;
  return <ModalDialog state={state} isDismissable={isDismissable} {...rest} />;
}
