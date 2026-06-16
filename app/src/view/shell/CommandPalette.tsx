// `CommandPalette` — the ⌘K palette STUB. 4a proves the seam only: a real
// focus-trapped modal overlay (react-aria `FocusScope` contains + restores focus,
// Escape + backdrop dismiss), labelled for the a11y tree. The palette CONTENT (the
// command list, search, actions) is evicted to Phase 5 — this renders a "Phase 5"
// placeholder body. Props-only: the open/close lifecycle is owned by the shell store.

import { useEffect } from "react";
import { FocusScope } from "react-aria";

import { Button } from "../components/Button";
import { Text } from "../components/Text";

export type CommandPaletteProps = {
  onClose: () => void;
};

export function CommandPalette({ onClose }: CommandPaletteProps) {
  // Escape dismisses (a document-level listener, so it fires regardless of focus
  // position within the trap).
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center px-4 pt-[18vh]">
      <button
        type="button"
        aria-label="Close command palette"
        onClick={onClose}
        className="absolute inset-0 bg-surface-canvas/70"
      />
      {/* react-aria FocusScope owns the modal focus trap — autoFocus is the trap's
          entry, not an arbitrary field-grab the no-autofocus rule guards against. */}
      {/* eslint-disable-next-line jsx-a11y/no-autofocus */}
      <FocusScope contain restoreFocus autoFocus>
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Command palette"
          className="relative z-10 w-full max-w-lg rounded-modal border border-seam-strong bg-surface-panel p-4"
        >
          <div className="flex items-center justify-between gap-4">
            <Text variant="cardTitle" as="h2">
              Command palette
            </Text>
            <Text variant="eyebrow" as="kbd" treatment="ink-quaternary">
              ⌘K
            </Text>
          </div>
          <Text variant="meta" as="p" treatment="ink-tertiary" className="mt-2">
            Search, jump, and run commands. The palette content lands in Phase 5.
          </Text>
          <div className="mt-4 flex justify-end">
            <Button tone="neutral" onPress={onClose}>
              Close
            </Button>
          </div>
        </div>
      </FocusScope>
    </div>
  );
}
