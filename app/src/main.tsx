import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import { BeadCardLane } from "./BeadCardLane";
// Self-hosted, local-first fonts (no CDN). The vendored @fontsource packages
// ship the @font-face rules + woff2 assets; Vite bundles them so type renders
// with no network dependency. styles.css declares the `--font-*` token stacks.
import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "./styles.css";

const root = document.getElementById("root");
if (!root) {
  throw new Error("missing #root");
}
// The scripted bead-card lane (R10, change 3b) is selected by a query param; the
// default entry stays the walking-skeleton `App`. Both are throwaway composition
// roots replaced by the real shell in change 4.
const Root = new URLSearchParams(window.location.search).get("lane") === "beadcard" ? BeadCardLane : App;
createRoot(root).render(
  <StrictMode>
    <Root />
  </StrictMode>,
);
