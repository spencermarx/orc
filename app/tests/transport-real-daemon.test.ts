// The real-transport lane — the gateway driven at the **node level against the real
// `fake-agent` daemon** (no Chromium; `wait_until` on observable state, no sleeps).
// Proves: connect + `?token` handshake, Subscribe → Snapshot → Delta fold, a command
// round-trip (`CommandResult`), the AgentStream ring filling from a launched run, and
// a forced socket drop → reconnect → resume from the in-memory cursor.
//
// The pure fold (gap/Resync/ordering) is exhaustively covered by `fold.test.ts` over
// synthetic frames — this lane is the real-socket complement (a real collaborator,
// not a mock).

import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { rmSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, describe, expect, it } from "vitest";

import { Gateway } from "../src/gateway/gateway";
import { WebSocketTransport } from "../src/gateway/transport";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

// Isolated from the e2e lane (its own port / tmux socket / db).
const PORT = 8801;
const TOKEN = "itest-token";
const TMUX_SOCKET = "orc-itest";
const DB_PATH = ".orc-runtime/itest.sqlite";
const FAKE_AGENT_BIN = "target/debug/fake-agent";
const URL = `ws://127.0.0.1:${PORT}/ws?token=${TOKEN}`;
const SYSTEM_PROJECT = "proj-system";

let daemon: ChildProcess | null = null;

/** Poll `pred` until true (the `wait_until` pattern — no fixed sleeps to mask a race). */
async function waitUntil(
  pred: () => boolean | Promise<boolean>,
  label: string,
  timeoutMs = 20_000,
): Promise<void> {
  const start = Date.now();
  while (!(await pred())) {
    if (Date.now() - start > timeoutMs) throw new Error(`waitUntil timed out: ${label}`);
    await new Promise((r) => setTimeout(r, 50));
  }
}

async function health(): Promise<boolean> {
  try {
    const res = await fetch(`http://127.0.0.1:${PORT}/health`);
    return res.ok;
  } catch {
    return false;
  }
}

beforeAll(async () => {
  execFileSync("cargo", ["build", "-q", "-p", "orcd", "-p", "fake-agent"], {
    cwd: repoRoot,
    stdio: "inherit",
    timeout: 300_000,
  });
  for (const suffix of ["", "-wal", "-shm"]) rmSync(path.join(repoRoot, DB_PATH + suffix), { force: true });
  try {
    execFileSync("tmux", ["-L", TMUX_SOCKET, "kill-server"], { stdio: "ignore" });
  } catch {
    // No leftover server — fine.
  }
  daemon = spawn(path.join(repoRoot, "target/debug/orcd"), [], {
    cwd: repoRoot,
    stdio: "ignore",
    env: {
      ...process.env,
      ORC_PORT: String(PORT),
      ORC_TOKEN: TOKEN,
      ORC_TMUX_SOCKET: TMUX_SOCKET,
      ORC_FAKE_AGENT_BIN: FAKE_AGENT_BIN,
      ORC_DB_PATH: DB_PATH,
    },
  });
  await waitUntil(health, "daemon /health", 60_000);
}, 360_000);

afterAll(() => {
  daemon?.kill("SIGKILL");
  try {
    execFileSync("tmux", ["-L", TMUX_SOCKET, "kill-server"], { stdio: "ignore" });
  } catch {
    // already gone
  }
  for (const suffix of ["", "-wal", "-shm"]) rmSync(path.join(repoRoot, DB_PATH + suffix), { force: true });
});

const launchEngineer = (gw: Gateway, id: string) =>
  gw.sendCommand({
    id,
    idempotency_key: id,
    kind: {
      family: "AgentControl",
      command: "Launch",
      harness: "Fake",
      role: "Engineer",
      inhabits: { entity: "Project", id: SYSTEM_PROJECT },
      label: "itest",
      persona: { persona: "Role", value: "Engineer" },
      kickoff: null,
    },
  });

const streamedText = (gw: Gateway) =>
  Object.values(gw.getSnapshot().streams)
    .flatMap((r) => r.chunks)
    .join("");

describe("gateway over the real fake-agent daemon", () => {
  it("connects, round-trips a command, and fills the AgentStream ring", async () => {
    // Capture the live transport so we can later simulate an unexpected drop.
    let transport: WebSocketTransport | null = null;
    const gw = new Gateway(URL, {
      transportFactory: (url) => (transport = new WebSocketTransport(url)),
    });
    gw.connect();
    gw.subscribeTopic(SYSTEM_PROJECT, { topic: "Fleet" });
    gw.sendCommand({
      id: "itest-ping",
      idempotency_key: "itest-ping",
      kind: { family: "AgentControl", command: "Ping", nonce: "hello" },
    });
    launchEngineer(gw, "itest-launch");

    await waitUntil(() => gw.getSnapshot().connection === "Connected", "connected");
    await waitUntil(() => gw.getSnapshot().commandResults["itest-ping"]?.outcome === "Applied", "ping Applied");
    await waitUntil(() => /fake-agent ready|done thinking/.test(streamedText(gw)), "agent streamed");

    // ── Forced socket drop → reconnect → resume from the in-memory cursor ──────────
    const beforeRuns = Object.keys(gw.getSnapshot().runs).length;
    expect(beforeRuns).toBeGreaterThan(0);
    transport!.socket!.close(); // an unexpected drop (not Gateway.disconnect())

    await waitUntil(() => gw.getSnapshot().connection === "Reconnecting", "saw reconnecting");
    await waitUntil(() => gw.getSnapshot().connection === "Connected", "reconnected");
    // State survived the drop (resume, not cold-load) — the roster is still present.
    expect(Object.keys(gw.getSnapshot().runs).length).toBeGreaterThanOrEqual(beforeRuns);

    // The resumed socket still round-trips a fresh command.
    gw.sendCommand({
      id: "itest-ping-2",
      idempotency_key: "itest-ping-2",
      kind: { family: "AgentControl", command: "Ping", nonce: "again" },
    });
    await waitUntil(() => gw.getSnapshot().commandResults["itest-ping-2"]?.outcome === "Applied", "second ping Applied");

    gw.disconnect();
    expect(gw.getSnapshot().connection).toBe("Disconnected");
  }, 60_000);

  it("cold-seeds the War-Log on a fresh (project, Fleet) subscribe (BF-3)", async () => {
    // Drive some durable Fleet activity on a first gateway (a launch fans out
    // GoalCreated/AgentSpawned/… into the War-Log).
    const driver = new Gateway(URL);
    driver.connect();
    driver.subscribeTopic(SYSTEM_PROJECT, { topic: "Fleet" });
    launchEngineer(driver, "itest-seed-driver");
    await waitUntil(() => driver.getSnapshot().connection === "Connected", "driver connected");
    await waitUntil(() => driver.getSnapshot().warLog.entries.length > 0, "driver saw live activity");
    driver.disconnect();

    // A SECOND, fresh gateway cold-loads: its live subscription replays only future
    // deltas (the War-Log is delta-only), so a non-empty dock here proves the
    // RecentActivity cold seed folded the recent tail rather than "No recent activity".
    const cold = new Gateway(URL);
    cold.connect();
    cold.subscribeTopic(SYSTEM_PROJECT, { topic: "Fleet" });
    await waitUntil(() => cold.getSnapshot().connection === "Connected", "cold connected");
    await waitUntil(() => cold.getSnapshot().warLog.entries.length > 0, "cold War-Log seeded");

    // The seeded tail is ordered oldest→newest by seq (no inversion from a late seed).
    const seqs = cold.getSnapshot().warLog.entries.map((e) => e.seq);
    expect(seqs).toEqual([...seqs].sort((a, b) => a - b));
    cold.disconnect();
  }, 60_000);
});
