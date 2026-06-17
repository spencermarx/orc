import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { AppRoot } from "./app-root";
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
// The single entry is the real application shell (`AppRoot`). The 3b/4a throwaway
// harness lanes (the walking-skeleton App + the bead-card lane) are retired: 4b's R10
// scripted browser lane proves the live chain on the real shell (no `?lane` scaffolding).
createRoot(root).render(
  <StrictMode>
    <AppRoot />
  </StrictMode>,
);
