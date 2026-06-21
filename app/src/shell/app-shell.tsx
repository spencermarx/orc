// `AppShell` — the composition root (the router's root-route component). It is THE
// place hooks are called and composed into the props-only `view/` chrome: it reads the
// matchMedia viewport, the canonical breadcrumb VM, the connection status, the shell
// store, and the live Fleet subscription, binds navigation, then mounts EXACTLY ONE
// shell (desktop or mobile — never a CSS dual-render). All session/view state lives in
// the shared-core providers ABOVE this component, so a breakpoint crossing swaps the
// shell tree while preserving route + back-stack + dock/reach + the live subscription
// (the state-continuity invariant — ADR-022). There is NO fifth `features/` layer: the
// regions are props-only molecules; this root does all the wiring.
//
// 4b brings the shell ALIVE: the live Dock (`useDock`), the R9 degraded-shell render
// map (the exhaustive `ConnectionStatus` switch), the Rejected-toast queue, the live
// "N live" count, and the per-route error boundary all compose here.

import { useEffect, type ReactNode } from "react";
import { Outlet, useNavigate, useRouterState } from "@tanstack/react-router";
import { House, Inbox } from "lucide-react";

import type { ConnectionStatus } from "../gateway";
import {
  CommandPalette,
  DesktopShell,
  DisconnectedOverlay,
  ErrorBoundary,
  Icon,
  MobileShell,
  ReconnectBanner,
  Toaster,
  type ShellChrome,
} from "../view";
import {
  useBreadcrumbs,
  useConnection,
  useDock,
  useLiveRunCount,
  useProtocolErrorToasts,
  useRejectionToasts,
  useShellDispatch,
  useShellState,
  useTopic,
  useViewport,
} from "../hooks";
import type { ShellState } from "../hooks";
import { entityRefForLocation, projectIdForLocation } from "../domain";
import { navTargetFor } from "../routes/locations";
import { useNodeLocation } from "./use-node-location";

/** The system project — fleet runs inhabit it; the Workspace/Inbox roots default here. */
const SYSTEM_PROJECT = "proj-system";

const selectSidebarCollapsed = (s: ShellState) => s.sidebarCollapsed;
const selectDockOpen = (s: ShellState) => s.dockOpen;
const selectPaletteOpen = (s: ShellState) => s.paletteOpen;
const selectToasts = (s: ShellState) => s.toasts;

export function AppShell() {
  const viewport = useViewport();
  const location = useNodeLocation();
  const breadcrumb = useBreadcrumbs(location);
  const connection = useConnection();
  const navigate = useNavigate();
  const pathname = useRouterState({ select: (s) => s.location.pathname });

  const sidebarCollapsed = useShellState(selectSidebarCollapsed);
  const dockOpen = useShellState(selectDockOpen);
  const paletteOpen = useShellState(selectPaletteOpen);
  const toasts = useShellState(selectToasts);
  const dispatch = useShellDispatch();

  // The live data spine: subscribe the active project's Fleet topic (the War-Log + the
  // run roster + the "N live" count all fold from it), resolve the live Dock view-model,
  // count the live runs, and surface command rejections as toasts.
  const activeProject = projectIdForLocation(location) ?? SYSTEM_PROJECT;
  const nativeEntity = entityRefForLocation(location);
  const disconnected = connection === "Disconnected";

  useTopic(activeProject, { topic: "Fleet" });
  const dock = useDock(activeProject, nativeEntity, disconnected);
  const liveCount = useLiveRunCount();
  useRejectionToasts();
  // Protocol-level `WireError`s are surfaced here (R9 toast), not swallowed and not a
  // per-surface "error" state — they are global connection signals (N-1).
  useProtocolErrorToasts();

  // ⌘K opens the palette stub (the keybinding seam; the focus-trap is the palette's).
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        dispatch({ type: "setPaletteOpen", open: true });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dispatch]);

  // Bind each non-current breadcrumb segment to its canonical-ancestor route (in-app
  // back — NOT browser history). The drill/jump pushes/rewrites come from elsewhere
  // (nav affordances / DAG node tap); the URL is always the current node's canonical
  // path, so the breadcrumb re-derives correctly after either.
  const segments = breadcrumb.segments.map((segment) => ({
    label: segment.label,
    id: segment.id,
    isCurrent: segment.isCurrent,
    onSelect: segment.isCurrent ? undefined : () => navigate(navTargetFor(segment.location)),
  }));

  const primaryNav = [
    {
      key: "hub",
      label: "Hub",
      icon: <Icon icon={House} size={16} />,
      active: location.node === "Workspace",
      onSelect: () => navigate(navTargetFor({ node: "Workspace" })),
    },
    {
      key: "inbox",
      label: "Inbox",
      icon: <Icon icon={Inbox} size={16} />,
      active: location.node === "Inbox",
      onSelect: () => navigate(navTargetFor({ node: "Inbox" })),
    },
  ];

  const chrome: ShellChrome = {
    segments,
    primaryNav,
    connectionLabel: connection.toLowerCase(),
    // The live nub pulses ONLY when Connected (a dead/reconnecting daemon shows none).
    connected: connection === "Connected",
    liveCount,
    sidebarCollapsed,
    onToggleSidebar: () => dispatch({ type: "toggleSidebar" }),
    onOpenPalette: () => dispatch({ type: "setPaletteOpen", open: true }),
    dockOpen,
    dock,
    // The route region is wrapped in a per-route error boundary: a render throw degrades
    // THIS region to a recoverable surface while the chrome (nav, dock, seam) survives.
    // The route path is a reset key, so navigating away heals the region automatically.
    main: (
      <ErrorBoundary regionLabel="This view" resetKeys={[pathname]}>
        <Outlet />
      </ErrorBoundary>
    ),
  };

  return (
    <div className="relative h-full w-full">
      {viewport === "desktop" ? <DesktopShell {...chrome} /> : <MobileShell {...chrome} />}
      {degradedLayer(connection)}
      {paletteOpen && (
        <CommandPalette onClose={() => dispatch({ type: "setPaletteOpen", open: false })} />
      )}
      <Toaster toasts={toasts} onDismiss={(id) => dispatch({ type: "dismissToast", id })} />
    </div>
  );
}

/**
 * The R9 daemon-liveness render map — an **exhaustive** switch over the 4-arm
 * `ConnectionStatus` (`never` default), the product's core honesty ("reliability is the
 * product"). Connecting → no alarm (first connect, not a loss). Connected → full live.
 * Reconnecting → a non-blocking banner (the shell stays navigable). Disconnected → a
 * degraded overlay (the dock/composer are disabled by `useDock`'s `disabled` arm —
 * visible, never a silently-dead-but-interactive surface).
 */
function degradedLayer(connection: ConnectionStatus): ReactNode {
  switch (connection) {
    case "Connecting":
    case "Connected":
      return null;
    case "Reconnecting":
      return <ReconnectBanner />;
    case "Disconnected":
      return <DisconnectedOverlay />;
    default: {
      const _never: never = connection;
      return _never;
    }
  }
}
