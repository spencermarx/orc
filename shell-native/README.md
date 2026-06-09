# shell-native/

The **Tauri 2** project that wraps `app/` for native desktop (and, in Phase 7, native mobile):
the native window, OS notifications, deep links, tray, and packaging. The web UI connects to the
daemon over `ws://127.0.0.1:<port>` directly (not Tauri IPC); Tauri's CSP allows only
`ws://127.0.0.1:*`.

The daemon (`orcd`) is a standalone, OS-managed background service so the agent fleet outlives the
UI — the native shell is a client that attaches to it, not its parent. Tauri's sidecar mechanism is
used for *packaging* the daemon binary, never for window-lifetime process management.

Phase 0 does not build the native shell (e2e runs against the localhost web build). The Tauri
scaffold + packaging land in Phase 8.
