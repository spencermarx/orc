// Shared between the Playwright config (daemon env) and the spec (page URL).

export const DAEMON_PORT = 8799;
export const DAEMON_TOKEN = "e2e-token";
export const TMUX_SOCKET = "orc-e2e";
export const DB_PATH = ".orc-runtime/e2e.sqlite";
export const FAKE_AGENT_BIN = "target/debug/fake-agent";
export const APP_PORT = 4173;
