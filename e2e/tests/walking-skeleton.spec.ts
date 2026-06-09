import { expect, test } from "@playwright/test";

import { APP_PORT, DAEMON_PORT, DAEMON_TOKEN } from "../constants";

test("walking skeleton: daemon boots, UI connects, a command round-trips, the fake-agent streams", async ({
  page,
}) => {
  await page.goto(`http://localhost:${APP_PORT}/?port=${DAEMON_PORT}&token=${DAEMON_TOKEN}`);

  // The UI connects to the daemon over the localhost WebSocket.
  await expect(page.getByTestId("status")).toHaveText("connected", { timeout: 15_000 });

  // An idempotent command round-trips end to end.
  await expect(page.getByTestId("ping")).toHaveText("Applied", { timeout: 15_000 });

  // A fake-agent launched in a tmux pane streams its output through the daemon to the UI.
  await expect(page.getByTestId("output")).toContainText(/fake-agent ready|done thinking/, {
    timeout: 15_000,
  });
});
