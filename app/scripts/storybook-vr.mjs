// Storybook visual-regression + axe gate runner (in-repo baselines — NOT Chromatic).
// Serves the prebuilt static Storybook from a tiny static server, then runs
// `@storybook/test-runner` (Playwright/Chromium) against it with `--ci` so a
// missing/changed pixel baseline FAILS rather than silently re-writing. Determinism
// (pinned fonts, frozen animations, fixed viewport) lives in `.storybook/`.
//
// Usage: `storybook build` first, then `node scripts/storybook-vr.mjs`
// (the `test:storybook` package script chains both).

import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../storybook-static", import.meta.url));
const PORT = Number(process.env.SB_PORT ?? 6006);

const MIME = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".mjs": "text/javascript",
  ".json": "application/json",
  ".css": "text/css",
  ".woff2": "font/woff2",
  ".woff": "font/woff",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".map": "application/json",
  ".ico": "image/x-icon",
};

try {
  await stat(join(ROOT, "index.json"));
} catch {
  console.error("storybook-static/ not found — run `storybook build` first.");
  process.exit(1);
}

const server = createServer(async (req, res) => {
  try {
    let p = decodeURIComponent((req.url ?? "/").split("?")[0]);
    if (p === "/" || p.endsWith("/")) p += "index.html";
    const full = join(ROOT, normalize(p).replace(/^(\.\.[/\\])+/, ""));
    const body = await readFile(full);
    res.writeHead(200, { "content-type": MIME[extname(full)] ?? "application/octet-stream" });
    res.end(body);
  } catch {
    res.writeHead(404);
    res.end("not found");
  }
});

await new Promise((resolve) => server.listen(PORT, "127.0.0.1", resolve));

const runner = spawn(
  "test-storybook",
  ["--ci", "--url", `http://127.0.0.1:${PORT}`, "--maxWorkers=2"],
  { stdio: "inherit", shell: process.platform === "win32" },
);

runner.on("exit", (code) => {
  server.close();
  process.exit(code ?? 1);
});
