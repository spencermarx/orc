import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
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
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
