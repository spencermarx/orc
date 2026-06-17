// `DesktopShell` — the 3-zone desktop presentation (ADR-009): the collapsible Sidebar
// rail, then a column of the TopBar over the Main region, then the right-edge Dock
// slot. Props-only — it arranges the props-only region chrome from one `ShellChrome`.
// The mobile presentation of the SAME chrome is `MobileShell`; the matchMedia selector
// mounts exactly one of them.

import { Dock } from "./Dock";
import { Sidebar } from "./Sidebar";
import { TopBar } from "./TopBar";
import type { ShellChrome } from "./types";

export function DesktopShell({
  segments,
  primaryNav,
  connectionLabel,
  connected,
  liveCount,
  sidebarCollapsed,
  onToggleSidebar,
  onOpenPalette,
  dockOpen,
  dock,
  main,
}: ShellChrome) {
  return (
    <div className="flex h-full w-full overflow-hidden bg-surface-bg">
      <Sidebar primaryNav={primaryNav} collapsed={sidebarCollapsed} onToggle={onToggleSidebar} />
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar
          segments={segments}
          connectionLabel={connectionLabel}
          connected={connected}
          liveCount={liveCount}
          onOpenPalette={onOpenPalette}
        />
        <main className="min-h-0 flex-1 overflow-auto p-4">{main}</main>
      </div>
      {dockOpen && <Dock {...dock} variant="column" />}
    </div>
  );
}
