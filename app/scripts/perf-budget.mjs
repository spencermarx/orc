// Perf-budget CI check (design-tokens · "A recorded perf budget"). Surfaces the
// design-system/tooling layer's shipped size against a recorded ceiling so later
// frontend changes can't silently blow it. Run AFTER `vite build` (reads dist/).
//
//   pnpm --filter @orc/app run build && pnpm --filter @orc/app run perf:size
//
// Budgets are documented in docs/frontend/perf-budget.md. Fonts are the
// self-hosted woff2 subsets (local-first, no CDN); they are reported and bounded
// but are static assets, not the design-system code surface.

import { readFileSync, readdirSync, statSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { fileURLToPath, URL } from "node:url";

const distAssets = fileURLToPath(new URL("../dist/assets", import.meta.url));

// Recorded ceilings (gzipped for code, raw for font assets). Generous headroom
// over the change-1 baseline; they flag a regression, not today's size.
const BUDGETS = {
  cssGzipKb: 12, // the @theme token layer + generated utilities
  jsGzipKb: 140, // react + app shell + cva + lucide + TanStack Router (4a; board-justified)
  fontsRawKb: 600, // self-hosted Inter + JetBrains Mono woff2 subsets
};

function kb(bytes) {
  return Math.round((bytes / 1024) * 100) / 100;
}

let files;
try {
  files = readdirSync(distAssets);
} catch {
  console.error(`perf-budget: ${distAssets} not found — run \`pnpm run build\` first.`);
  process.exit(1);
}

let cssGzip = 0;
let jsGzip = 0;
let fontsRaw = 0;
for (const f of files) {
  const full = `${distAssets}/${f}`;
  if (f.endsWith(".css")) cssGzip += gzipSync(readFileSync(full)).length;
  else if (f.endsWith(".js")) jsGzip += gzipSync(readFileSync(full)).length;
  else if (f.endsWith(".woff2")) fontsRaw += statSync(full).size;
}

const rows = [
  ["CSS (tokens + utilities), gzip", kb(cssGzip), BUDGETS.cssGzipKb],
  ["JS (app + cva + lucide), gzip", kb(jsGzip), BUDGETS.jsGzipKb],
  ["Fonts (woff2 subsets), raw", kb(fontsRaw), BUDGETS.fontsRawKb],
];

let failed = false;
console.log("perf-budget — design-system/tooling layer:");
for (const [label, actual, ceiling] of rows) {
  const ok = actual <= ceiling;
  failed = failed || !ok;
  console.log(`  ${ok ? "✔" : "✗"} ${label}: ${actual} kB (ceiling ${ceiling} kB)`);
}

if (failed) {
  console.error("perf-budget: FAILED — a budget was exceeded (see above).");
  process.exit(1);
}
console.log("perf-budget: OK — within all recorded ceilings.");
