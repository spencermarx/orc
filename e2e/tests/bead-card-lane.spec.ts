import { expect, test } from "@playwright/test";

import { APP_PORT, DAEMON_PORT, DAEMON_TOKEN } from "../constants";

// R10 — the 3b transport+render leg: real localhost build + real daemon + a real
// `fake-agent` emitting real ANSI (alt-screen, a ticking spinner, `$`-led output).
// A thin harness composition root (`BeadCardLane`) wires ONE live bead-card over the
// gateway + hooks. Asserts: the mini-terminal renders PARSED lines (escapes never
// leak), the cursor blinks, and a real transport gap surfaces the honest seam.
//
// SEAM: the AgentStream is ephemeral — a *reconnect* resumes cleanly (the daemon
// re-Snapshots at head, resetting the cursor with no gap), so the seam is reached the
// way it really happens in production: a **dropped delta in transit** (backpressure /
// lossy transport). We proxy the WebSocket and drop a couple of live `AgentOutput`
// deltas mid-stream, forcing a seq gap the fold detects → the stream shows the honest
// "reconnected" seam, never a fabricated complete scrollback. (The full Dock/composer
// end-to-end chain is change 4.)
test("bead-card lane: chunks → parse → TerminalStream, with an honest gap seam", async ({ page }) => {
  // Proxy the daemon WebSocket so we can drop a few live AgentStream deltas on cue.
  let dropping = false;
  let dropped = 0;
  await page.routeWebSocket(/\/ws/, (ws) => {
    const server = ws.connectToServer();
    ws.onMessage((message) => server.send(message));
    server.onMessage((message) => {
      const text = typeof message === "string" ? message : "";
      const isOutputDelta =
        text.includes('"AgentStream"') && text.includes('"AgentOutput"') && text.includes('"Delta"');
      if (dropping && dropped < 2 && isOutputDelta) {
        dropped += 1; // drop it → the next delta's seq jumps → the fold sees a gap
        return;
      }
      ws.send(message);
    });
  });

  await page.goto(
    `http://localhost:${APP_PORT}/?lane=beadcard&port=${DAEMON_PORT}&token=${DAEMON_TOKEN}`,
  );

  // The harness connects to the daemon and launches a fake-agent.
  await expect(page.getByTestId("status")).toHaveText("connected", { timeout: 15_000 });

  // The mini-terminal renders the agent's output PARSED into stream lines.
  const card = page.getByTestId("bead-card");
  await expect(card).toContainText("fake-agent ready", { timeout: 15_000 });

  // Escape bytes never leak as visible text (alt-screen enter / erase-line are consumed).
  await expect(card).not.toContainText("1049");
  await expect(card).not.toContainText("[2K");

  // The cursor blinks while the run is working (the parsed-stream cursor element).
  await expect(card.getByTestId("cursor")).toBeVisible({ timeout: 15_000 });

  // Drop live deltas → a real seq gap → the honest seam (no fabricated scrollback).
  dropping = true;
  await expect(card).toContainText(/reconnected|earlier output not retained/i, { timeout: 15_000 });
});
