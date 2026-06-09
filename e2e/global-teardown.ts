import { execFileSync } from "node:child_process";

import { TMUX_SOCKET } from "./constants";

/** Reap the isolated tmux server (and its fake-agent panes) the daemon left behind. */
export default function globalTeardown(): void {
  try {
    execFileSync("tmux", ["-L", TMUX_SOCKET, "kill-server"], { stdio: "ignore" });
  } catch {
    // Already gone.
  }
}
