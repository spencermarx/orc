// `AppShell` — the composition root (the router's root-route component). It is THE
// place hooks are called and composed into the props-only `view/` chrome: it reads the
// matchMedia viewport, the canonical breadcrumb VM, the connection status, and the
// shell store, binds navigation, then mounts EXACTLY ONE shell (desktop or mobile —
// never a CSS dual-render). All of that state lives in the shared-core providers ABOVE
// this component (gateway + shell store + router), so a breakpoint crossing swaps the
// shell tree while preserving route + back-stack + dock/reach + the live subscription
// (the state-continuity invariant — ADR-022). There is NO fifth `features/` layer: the
// regions are props-only molecules; this root does all the wiring.

import { useEffect } from "react";
import { Outlet, useNavigate } from "@tanstack/react-router";
import { House, Inbox } from "lucide-react";

import { CommandPalette, DesktopShell, Icon, MobileShell, type ShellChrome } from "../view";
import {
  useBreadcrumbs,
  useConnection,
  useShellDispatch,
  useShellState,
  useViewport,
} from "../hooks";
import { navTargetFor } from "../routes/locations";
import { useNodeLocation } from "./use-node-location";

const selectSidebarCollapsed = (s: { sidebarCollapsed: boolean }) => s.sidebarCollapsed;
const selectDockOpen = (s: { dockOpen: boolean }) => s.dockOpen;
const selectPaletteOpen = (s: { paletteOpen: boolean }) => s.paletteOpen;

export function AppShell() {
  const viewport = useViewport();
  const location = useNodeLocation();
  const breadcrumb = useBreadcrumbs(location);
  const connection = useConnection();
  const navigate = useNavigate();

  const sidebarCollapsed = useShellState(selectSidebarCollapsed);
  const dockOpen = useShellState(selectDockOpen);
  const paletteOpen = useShellState(selectPaletteOpen);
  const dispatch = useShellDispatch();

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
  // (nav affordances / ⌘K in Phase 5); the URL is always the current node's canonical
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
    connected: connection === "Connected",
    liveCount: 0, // placeholder — the live fleet count wires in 4b
    sidebarCollapsed,
    onToggleSidebar: () => dispatch({ type: "toggleSidebar" }),
    onOpenPalette: () => dispatch({ type: "setPaletteOpen", open: true }),
    dockOpen,
    main: <Outlet />,
  };

  return (
    <>
      {viewport === "desktop" ? <DesktopShell {...chrome} /> : <MobileShell {...chrome} />}
      {paletteOpen && (
        <CommandPalette onClose={() => dispatch({ type: "setPaletteOpen", open: false })} />
      )}
    </>
  );
}
