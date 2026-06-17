// The props-only shell-chrome view-models. These are STRUCTURAL types (no domain
// logic, no gateway, no router) — the composition root resolves hooks into these and
// passes them down, so the `view/shell` chrome stays presentational (dep-cruiser
// keeps it hook/gateway-free). Both `DesktopShell` and `MobileShell` consume the same
// `ShellChrome`, differing only in region placement (the responsive re-composition).

import type { ReactNode } from "react";

import type { DockVM } from "./Dock";

/** A breadcrumb segment — display label + machine-truth id + the in-app back handler. */
export type BreadcrumbSegmentVM = {
  label: string;
  /** The machine-truth id (`null` for the term-only Workspace/Inbox roots). */
  id: string | null;
  isCurrent: boolean;
  /** Navigate to this segment's canonical ancestor (absent on the current segment). */
  onSelect?: () => void;
};

/** A primary-nav destination (Hub / Inbox) — rendered in the sidebar and bottom tabs. */
export type ShellNavItem = {
  key: string;
  label: string;
  /** The Lucide glyph for this destination (props-only — the component renders it). */
  icon: ReactNode;
  active: boolean;
  onSelect: () => void;
};

/** The full shell chrome the composition root hands to whichever shell mounts. */
export type ShellChrome = {
  /** The canonical breadcrumb back-stack (current segment last). */
  segments: readonly BreadcrumbSegmentVM[];
  /** The top-level destinations (Hub / Inbox). */
  primaryNav: readonly ShellNavItem[];
  /** The connection status label (e.g. "connected") — view-neutral (no gateway type). */
  connectionLabel: string;
  /** Whether the daemon link is live (drives the live nub; the degraded shell is 4b). */
  connected: boolean;
  /** The count of live agents — `useConnection` gates the nub; this supplies N. */
  liveCount: number;
  sidebarCollapsed: boolean;
  onToggleSidebar: () => void;
  /** Open the ⌘K palette stub. */
  onOpenPalette: () => void;
  /** Whether the Dock region is open (chrome state). */
  dockOpen: boolean;
  /** The live Dock view-model the shell renders in its Dock region (one VM, two chromes). */
  dock: DockVM;
  /** The active route's placeholder main (the router `<Outlet/>`). */
  main: ReactNode;
};
