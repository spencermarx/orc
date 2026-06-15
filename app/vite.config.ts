import { fileURLToPath, URL } from "node:url";

import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// Four-layer path aliases (mirror tsconfig `paths` + .dependency-cruiser.cjs).
const alias = {
  "@domain": fileURLToPath(new URL("./src/domain", import.meta.url)),
  "@gateway": fileURLToPath(new URL("./src/gateway", import.meta.url)),
  "@view": fileURLToPath(new URL("./src/view", import.meta.url)),
  "@hooks": fileURLToPath(new URL("./src/hooks", import.meta.url)),
};

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias },
  server: { port: 5173, strictPort: true },
  preview: { port: 4173, strictPort: true },
});
