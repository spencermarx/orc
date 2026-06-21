import { expect, test } from "@playwright/test";

import { APP_PORT, DAEMON_PORT, DAEMON_TOKEN } from "../constants";

// Ordered `r11-` (after `r10-`) deliberately: the e2e lane runs `workers: 1` against ONE
// shared daemon with no per-spec reset, and `r10` binds to the first run in the roster
// (`selectFirstRun`). This spec launches its own run, so it runs AFTER `r10` to preserve
// `r10`'s clean-daemon precondition (this spec keys off the project's goals/Fleet, never
// `selectFirstRun`, so `r10`'s leftover run is harmless here).
//
// Phase-5 change (2) — the Project (§13) surface end-to-end on the REAL shell against the
// real `orcd` + a real `fake-agent`. Proves the two acceptance legs the unit/RTL lanes
// cannot: (a) the surface composes responsively at BOTH viewports (desktop = bento +
// Goal-History table; mobile = goals only, no history table per §29.9), and (b) the BF-3
// War-Log cold seed — the OrchestratorSurface dock is NON-EMPTY on a cold load (the
// launched run's recent tail rode the `RecentActivity` seed, not just live deltas).

const SYSTEM_PROJECT = "proj-system";
const DAEMON_WS = `ws://127.0.0.1:${DAEMON_PORT}/ws?token=${DAEMON_TOKEN}`;
const PROJECT_ROUTE = `/p/${SYSTEM_PROJECT}`;

/** The launch command (inhabiting the system project) — drives durable Fleet activity. */
const LAUNCH = {
  type: "Command",
  data: {
    id: "proj-launch",
    idempotency_key: "proj-launch",
    kind: {
      family: "AgentControl",
      command: "Launch",
      harness: "Fake",
      role: "Engineer",
      inhabits: { entity: "Project", id: SYSTEM_PROJECT },
      label: "proj",
      persona: { persona: "Role", value: "Engineer" },
      kickoff: null,
    },
  },
};

test("Project §13 surface: both viewports + the BF-3 cold-seeded dock", async ({ page }) => {
  // (1) Launch a run over a SEPARATE Node-side WebSocket FIRST, so durable Fleet activity
  // exists in the daemon log BEFORE the page loads — a later cold subscribe must backfill
  // it via the RecentActivity seed (not merely receive new live deltas).
  const sideWs = new WebSocket(DAEMON_WS);
  await new Promise<void>((resolve, reject) => {
    sideWs.onopen = () => {
      sideWs.send(JSON.stringify(LAUNCH));
      resolve();
    };
    sideWs.onerror = () => reject(new Error("side WS failed to open"));
  });

  // (2) Desktop: the Project surface composes the header + goals bento + the Goal-History
  // table (the §13 desktop two-column shape).
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto(`http://localhost:${APP_PORT}${PROJECT_ROUTE}?port=${DAEMON_PORT}&token=${DAEMON_TOKEN}`);
  await expect(page.getByTestId("status")).toHaveText("connected", { timeout: 15_000 });

  const main = page.getByTestId("main-project");
  await expect(main).toBeVisible();
  await expect(main.getByRole("heading", { name: "Goal history" })).toBeVisible();

  // (3) The BF-3 cold seed: the OrchestratorSurface dock's War-Log is NON-EMPTY on this
  // cold load — the launched run's recent tail rode the RecentActivity seed. The honest
  // empty ("No recent activity yet.") must NOT be shown.
  const warLog = page.getByRole("region", { name: "War log" });
  await expect(warLog).toBeVisible();
  await expect(page.getByTestId("war-log-empty")).toBeHidden({ timeout: 15_000 });
  await expect(warLog.getByRole("listitem").first()).toBeVisible({ timeout: 15_000 });

  // (4) Mobile: the goals section only — the Goal-History table is omitted (§29.9).
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(main.getByRole("heading", { name: "Goal history" })).toBeHidden();
  await expect(main).toBeVisible();
});
