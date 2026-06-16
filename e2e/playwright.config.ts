import { fileURLToPath } from "node:url";
import path from "node:path";

import { defineConfig, devices } from "@playwright/test";

import { APP_PORT, DAEMON_PORT, DAEMON_TOKEN, DB_PATH, FAKE_AGENT_BIN, TMUX_SOCKET } from "./constants";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

export default defineConfig({
  testDir: "./tests",
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: 0, // zero retries — a flake here is a real bug
  workers: 1,
  reporter: "list",
  globalSetup: "./global-setup.ts",
  globalTeardown: "./global-teardown.ts",
  use: {
    baseURL: `http://localhost:${APP_PORT}`,
    trace: "on-first-retry",
  },
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
  webServer: [
    {
      // The real daemon: build the Rust binaries, then boot orcd against an isolated tmux socket.
      command: "cargo build -q -p orcd -p fake-agent && target/debug/orcd",
      cwd: repoRoot,
      url: `http://127.0.0.1:${DAEMON_PORT}/health`,
      timeout: 180_000,
      reuseExistingServer: false,
      stdout: "pipe",
      stderr: "pipe",
      env: {
        ORC_PORT: String(DAEMON_PORT),
        ORC_TOKEN: DAEMON_TOKEN,
        ORC_TMUX_SOCKET: TMUX_SOCKET,
        ORC_FAKE_AGENT_BIN: FAKE_AGENT_BIN,
        ORC_DB_PATH: DB_PATH,
        // A longer-streaming fake-agent script: keeps the walking-skeleton's
        // "fake-agent ready"/"done thinking" lines while giving the bead-card lane
        // (R10, 3b) a multi-second working window so a forced offline overlaps live
        // output — the ephemeral AgentStream then re-subscribes with a gap on
        // reconnect, surfacing the honest seam deterministically.
        ORC_FAKE_SCRIPT: path.join(repoRoot, "e2e/fixtures/bead-lane.jsonl"),
      },
    },
    {
      // The localhost web build (Playwright tests the real web build, per ADR/r-fe).
      command: "pnpm --filter @orc/app run build && pnpm --filter @orc/app run preview",
      cwd: repoRoot,
      url: `http://localhost:${APP_PORT}`,
      timeout: 180_000,
      reuseExistingServer: false,
    },
  ],
});
