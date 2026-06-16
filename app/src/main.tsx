import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { AppRoot } from "./app-root";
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
// The default entry is the real application shell (`AppRoot`). The scripted bead-card
// lane (R10, change 3b) is still selected by a query param — a thin throwaway harness
// kept for its Playwright spec until 4b's end-to-end lane subsumes it.
const Root = new URLSearchParams(window.location.search).get("lane") === "beadcard" ? BeadCardLane : AppRoot;
createRoot(root).render(
  <StrictMode>
    <Root />
  </StrictMode>,
);
