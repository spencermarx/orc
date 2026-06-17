import { expect, test, type WebSocketRoute } from "@playwright/test";

import { APP_PORT, DAEMON_PORT, DAEMON_TOKEN } from "../constants";

// R10 — the change-4b end-to-end gate. The full chained agent flow on the REAL shell
// (no `?lane` harness) against the real `orcd` + a real `fake-agent` emitting real ANSI.
// It proves the live chain the unit/RTL lanes cannot: real transport + real parsed
// output + the real Composer command path + the honest reconnect seam + reconnect-resume.
//
//   connect+auth → the shell renders (Connecting→Connected, nub) → a run is launched →
//   the Session main mounts the live TerminalStream + Composer → Composer Working (Stop
//   shown) → Awaiting(Permission) → Approve (a real `AnswerPrompt` via the Composer) →
//   the run resumes → a dropped-delta gap surfaces the honest "reconnected" seam → a
//   forced socket drop shows the non-blocking Reconnecting banner → auto-reconnect →
//   recovery (the durable Fleet + transcript resume, back to Connected).
//
// HOMED to the Phase-5 surface that consumes it — `add-phase5-backend-predecessors`
// UNBLOCKED these at the backend; the live wall-clock leg lands with its surface (the
// predecessor pattern), see v2-specs/_planning/backend-follow-ups.md:
//   • Stalled→respawn LIVE — now boot-configurable via `ORC_HEALTH_STALL_MS` /
//     `ORC_HEALTH_RESTART_MS` / `ORC_HEALTH_MAX_RESPAWNS` (BF-5), so a fast-policy daemon
//     drives stall→respawn in wall-clock. Its own lane (a fast policy conflicts with this
//     lane's long working windows); lands with the Phase-5 Session health surface. The
//     FRONTEND fold+render is proven in app `dock.test.tsx`.
//   • An Inbox condition appear+auto-clear LIVE — a bare fleet run's `Question`/`Unknown`
//     await now raises + auto-clears an Inbox `QUESTION` on its inhabiting project (BF-6,
//     locked by the `daemon/store` test `a_bare_fleet_run_question_surfaces_on_its_project_and_clears`).
//     Lands with the Phase-5 Inbox surface. The frontend fold+render is proven in app
//     `dock.test.tsx`.
//   • The Disconnected overlay arm (the gateway reaches `Disconnected` only on a
//     deliberate teardown / pre-connect, never on a network drop — a drop is
//     `Reconnecting`) — the full ConnectionStatus render map is proven in app
//     `resilience.test.tsx`.

const SYSTEM_PROJECT = "proj-system";
const DAEMON_WS = `ws://127.0.0.1:${DAEMON_PORT}/ws?token=${DAEMON_TOKEN}`;
const SESSION_ROUTE = `/p/${SYSTEM_PROJECT}/g/g-r10/b/b-r10`;

/** The launch command (inhabiting the system project) — sent over a side WebSocket. */
const LAUNCH = {
  type: "Command",
  data: {
    id: "r10-launch",
    idempotency_key: "r10-launch",
    kind: {
      family: "AgentControl",
      command: "Launch",
      harness: "Fake",
      role: "Engineer",
      inhabits: { entity: "Project", id: SYSTEM_PROJECT },
      label: "r10",
      persona: { persona: "Role", value: "Engineer" },
      kickoff: null,
    },
  },
};

const isAgentStreamOutput = (text: string): boolean =>
  text.includes('"AgentStream"') && text.includes('"AgentOutput"') && text.includes('"Delta"');

test("R10: connect → drill → Composer Working→Permission→answered → seam → reconnect-resume", async ({
  page,
}) => {
  // Proxy ONLY the shell's WebSocket (the page context). We use it to (a) drop a couple
  // of live AgentStream deltas on cue → an honest seam, and (b) force a socket drop +
  // reject a few reconnect attempts → the Reconnecting banner is deterministically
  // observable, then recovery. The launch rides a SEPARATE Node-side socket (below),
  // which is not proxied — so `routeWs` always tracks the shell's own socket.
  let dropping = false;
  let dropped = 0;
  let blockReconnects = 0;
  let connections = 0;
  let routeWs: WebSocketRoute | null = null;
  await page.routeWebSocket(/\/ws/, (ws) => {
    connections += 1;
    routeWs = ws;
    // Reject the post-drop reconnect attempts so the gateway stays Reconnecting long
    // enough for the banner to be asserted, then let it through → recovery.
    if (connections > 1 && blockReconnects > 0) {
      blockReconnects -= 1;
      ws.close();
      return;
    }
    const server = ws.connectToServer();
    ws.onMessage((message) => server.send(message));
    server.onMessage((message) => {
      const text = typeof message === "string" ? message : "";
      if (dropping && dropped < 2 && isAgentStreamOutput(text)) {
        dropped += 1; // drop → the next delta's seq jumps → the fold sees a gap → seam
        return;
      }
      ws.send(message);
    });
  });

  // (1) Connect + auth → the shell renders at the Session route (Connecting→Connected).
  await page.goto(`http://localhost:${APP_PORT}${SESSION_ROUTE}?port=${DAEMON_PORT}&token=${DAEMON_TOKEN}`);
  await expect(page.getByTestId("status")).toHaveText("connected", { timeout: 15_000 });
  await expect(page.getByRole("img", { name: "daemon live" })).toBeVisible();

  const main = page.getByTestId("main-session");
  await expect(main).toBeVisible();
  await expect(main.getByTestId("session-waiting")).toBeVisible();

  // (2) Launch a run over a SEPARATE Node-side WebSocket (not proxied). The shell,
  // subscribed to the system project's Fleet topic, discovers the spawned run.
  const sideWs = new WebSocket(DAEMON_WS);
  await new Promise<void>((resolve, reject) => {
    sideWs.onopen = () => {
      sideWs.send(JSON.stringify(LAUNCH));
      resolve();
    };
    sideWs.onerror = () => reject(new Error("side WS failed to open"));
  });

  // (3) The Session main mounts the live transcript — real PARSED output (escapes never
  // leak), with the blinking cursor (the run is Working).
  await expect(main).toContainText("fake-agent ready", { timeout: 15_000 });
  await expect(main).not.toContainText("1049"); // alt-screen enter consumed
  await expect(main).not.toContainText("[2K"); // erase-line consumed
  await expect(main.getByTestId("cursor")).toBeVisible({ timeout: 15_000 });

  // (4) Composer Working → the live arm shows Stop (the "Stop removed, not disabled" rule).
  await expect(main.getByRole("button", { name: "Stop the agent" })).toBeVisible({ timeout: 15_000 });

  // (5) Working → Awaiting(Permission): the typed Approve/Deny affordance (derivable,
  // not BF-1-blocked). Approving fires a real `AnswerPrompt{Approve}` via the Composer.
  const approve = main.getByRole("button", { name: "Approve" });
  await expect(approve).toBeVisible({ timeout: 15_000 });
  await expect(main.getByRole("button", { name: "Deny" })).toBeVisible();
  await approve.click();

  // (6) Answered → the run resumes (the transcript continues past the permission).
  await expect(main).toContainText("edit applied", { timeout: 15_000 });

  // (7) Drop a couple of live AgentStream deltas → an honest "reconnected" seam (the
  // ephemeral bytes are gone; never a fabricated complete scrollback).
  dropping = true;
  await expect(main).toContainText(/reconnected|earlier output not retained/i, { timeout: 15_000 });

  // (8) Force a socket drop (and stall a few reconnects) → the NON-BLOCKING Reconnecting
  // banner, then auto-reconnect → recovery: the durable Fleet + transcript resume.
  expect(routeWs).not.toBeNull();
  blockReconnects = 3;
  await routeWs!.close();
  await expect(page.getByTestId("reconnect-banner")).toBeVisible({ timeout: 15_000 });
  await expect(page.getByTestId("status")).toHaveText("connected", { timeout: 15_000 });
  await expect(page.getByTestId("reconnect-banner")).toBeHidden();
  await expect(main).toContainText("fake-agent ready"); // the durable transcript survived

  sideWs.close();
});
