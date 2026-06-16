// `useViewport` — the `matchMedia` shell selector, bridged via `useSyncExternalStore`
// (no new dep). The shell that mounts is chosen by this ONE hook (mount exactly one
// shell — never a CSS dual-render): `desktop` ≥ the breakpoint, else `mobile`. All
// session/view state lives ABOVE the shell in the shared core, so a breakpoint
// crossing swaps the shell tree while preserving route + back-stack + dock/reach +
// the live subscription (the state-continuity invariant — ADR-022).

import { useSyncExternalStore } from "react";

export type Viewport = "desktop" | "mobile";

/** The desktop breakpoint — below it the mobile shell mounts (§29 phone chrome). */
export const DESKTOP_QUERY = "(min-width: 768px)";

const subscribeDesktop = (onChange: () => void): (() => void) => {
  const mql = window.matchMedia(DESKTOP_QUERY);
  mql.addEventListener("change", onChange);
  return () => mql.removeEventListener("change", onChange);
};

const getDesktopSnapshot = (): boolean => window.matchMedia(DESKTOP_QUERY).matches;

// SSR is off (ADR-021 SPA-only); the hydration default is the desktop shell.
const getServerSnapshot = (): boolean => true;

export function useViewport(): Viewport {
  const isDesktop = useSyncExternalStore(subscribeDesktop, getDesktopSnapshot, getServerSnapshot);
  return isDesktop ? "desktop" : "mobile";
}
