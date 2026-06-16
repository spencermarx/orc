// `TopBar` — the desktop ~46px top bar: the breadcrumb on the left, the live nub +
// "N live" + the ⌘K trigger on the right. Props-only; the breadcrumb segments and the
// ⌘K handler come from the composition root. The connection state is surfaced as a
// view-neutral label (no gateway type crosses into `view/`) so the walking-skeleton
// e2e can read it; the live degraded-shell treatment is 4b.

import { cn } from "../cn";
import { CommandTrigger } from "../components/CommandTrigger";
import { LiveNub } from "../components/LiveNub";
import { Text } from "../components/Text";
import { Breadcrumb } from "./Breadcrumb";
import type { ShellChrome } from "./types";

export type TopBarProps = Pick<
  ShellChrome,
  "segments" | "connectionLabel" | "connected" | "liveCount" | "onOpenPalette"
> & { className?: string };

export function TopBar({
  segments,
  connectionLabel,
  connected,
  liveCount,
  onOpenPalette,
  className,
}: TopBarProps) {
  return (
    <header
      className={cn(
        "flex h-[46px] shrink-0 items-center justify-between gap-4 border-b border-seam bg-surface-raised px-4",
        className,
      )}
    >
      <Breadcrumb segments={segments} className="flex-1" />
      <div className="flex shrink-0 items-center gap-3">
        <span className="flex items-center gap-1.5" data-testid="live-indicator">
          {connected && <LiveNub label="daemon live" />}
          <Text variant="meta" data-testid="status">
            {connectionLabel}
          </Text>
          <Text variant="meta" treatment="ink-quaternary">
            · {liveCount} live
          </Text>
        </span>
        <CommandTrigger label="Search or command" onPress={onOpenPalette} className="w-56" />
      </div>
    </header>
  );
}
