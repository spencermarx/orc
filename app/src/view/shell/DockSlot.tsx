// `DockSlot` — the Dock REGION placeholder. In 4a this is a structural slot only:
// the desktop right-edge ~312px column (and, on mobile, the pull-up conversation-bar
// region) that the live Dock CONTAINER fills in change 4b. It renders a labelled empty
// state so the region is visible and laid out, never a fabricated transcript.

import { SquareTerminal } from "lucide-react";

import { cn } from "../cn";
import { Icon } from "../components/Icon";
import { Text } from "../components/Text";

export type DockSlotProps = {
  /** The mobile conversation-bar presentation is a short bottom strip, not a column. */
  variant?: "column" | "bar";
  className?: string;
};

export function DockSlot({ variant = "column", className }: DockSlotProps) {
  if (variant === "bar") {
    return (
      <section
        aria-label="Conversation"
        className={cn(
          "flex shrink-0 items-center gap-2 border-t border-seam bg-surface-raised px-4 py-2",
          className,
        )}
      >
        <Icon icon={SquareTerminal} size={16} className="text-ink-tertiary" />
        <Text variant="meta" treatment="ink-tertiary">
          Conversation — live in change 4b
        </Text>
      </section>
    );
  }

  return (
    <section
      aria-label="Dock"
      className={cn(
        "flex w-[312px] shrink-0 flex-col gap-2 border-l border-seam bg-surface-raised p-4",
        className,
      )}
    >
      <div className="flex items-center gap-2">
        <Icon icon={SquareTerminal} size={16} className="text-ink-tertiary" />
        <Text variant="eyebrow">Dock</Text>
      </div>
      <Text variant="meta" treatment="ink-quaternary">
        The live Dock (Composer + transcript, Native / Reach) wires up in change 4b.
      </Text>
    </section>
  );
}
