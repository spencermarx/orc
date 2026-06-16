import { expect, test } from "@playwright/test";

import { APP_PORT, DAEMON_PORT, DAEMON_TOKEN } from "../constants";

// Re-pointed for change 4a: the real application shell replaced the throwaway
// walking-skeleton pane. This proves the structural shell over the real transport —
// the daemon boots, the UI connects over the localhost WebSocket (the shared core
// owns the connection), and the shell renders at the Hub with the canonical
// breadcrumb. The full live chain (Dock + Composer + the scripted flow) is change
// 4b's R10 lane; here we assert navigation/connection correctness with zero live data.
test("shell: the daemon boots, the UI connects, and the shell renders at the Hub", async ({
  page,
}) => {
  await page.goto(`http://localhost:${APP_PORT}/?port=${DAEMON_PORT}&token=${DAEMON_TOKEN}`);

  // The shell's shared core connects to the daemon over the localhost WebSocket.
  await expect(page.getByTestId("status")).toHaveText("connected", { timeout: 15_000 });

  // The desktop shell rendered: the Hub placeholder main is mounted, with the
  // canonical breadcrumb resolved from the route.
  await expect(page.getByTestId("main-hub")).toBeVisible({ timeout: 15_000 });
  await expect(page.getByRole("navigation", { name: "Breadcrumb" })).toContainText("Workspace");
});
