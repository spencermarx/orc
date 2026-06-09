import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { DB_PATH, TMUX_SOCKET } from "./constants";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/** Start from a clean slate: kill any leftover isolated tmux server and remove the e2e database. */
export default function globalSetup(): void {
  try {
    execFileSync("tmux", ["-L", TMUX_SOCKET, "kill-server"], { stdio: "ignore" });
  } catch {
    // No server to kill — fine.
  }
  for (const suffix of ["", "-wal", "-shm"]) {
    const p = path.join(repoRoot, DB_PATH + suffix);
    fs.rmSync(p, { force: true });
  }
}
