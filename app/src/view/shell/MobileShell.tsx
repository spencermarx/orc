// `MobileShell` — the §29 mobile presentation (ADR-009, day-one): a top app bar
// (breadcrumb + live nub + ⌘K), the scroll region (the Main / `<Outlet/>`), the Dock
// re-composed as a pull-up conversation-bar strip, and the bottom tab bar. Props-only,
// over the SAME `ShellChrome` the desktop shell consumes — desktop chrome (the sidebar
// tree, hover rails) never mounts here (the matchMedia selector mounts exactly one
// shell). Native gestures/haptics are Phase 7.

import { Command } from "lucide-react";

import { Button } from "../components/Button";
import { Icon } from "../components/Icon";
import { LiveNub } from "../components/LiveNub";
import { Text } from "../components/Text";
import { BottomTabBar } from "./BottomTabBar";
import { Breadcrumb } from "./Breadcrumb";
import { Dock } from "./Dock";
import type { ShellChrome } from "./types";

export function MobileShell({
  segments,
  primaryNav,
  connectionLabel,
  connected,
  liveCount,
  onOpenPalette,
  dockOpen,
  dock,
  main,
}: ShellChrome) {
  return (
    <div className="flex h-full w-full flex-col overflow-hidden bg-surface-bg">
      <header className="flex h-[46px] shrink-0 items-center justify-between gap-2 border-b border-seam bg-surface-raised px-3">
        <Breadcrumb segments={segments} className="flex-1" />
        <div className="flex shrink-0 items-center gap-2">
          <span className="flex items-center gap-1" data-testid="live-indicator">
            {connected && <LiveNub label="daemon live" />}
            <Text variant="meta" data-testid="status">
              {connectionLabel}
            </Text>
            <Text variant="meta" treatment="ink-quaternary">
              · {liveCount}
            </Text>
          </span>
          <Button tone="quiet" aria-label="Search or command" onPress={onOpenPalette} className="px-1.5">
            <Icon icon={Command} size={16} />
          </Button>
        </div>
      </header>

      <main className="min-h-0 flex-1 overflow-auto p-3">{main}</main>

      {dockOpen && <Dock {...dock} variant="bar" />}
      <BottomTabBar primaryNav={primaryNav} />
    </div>
  );
}
