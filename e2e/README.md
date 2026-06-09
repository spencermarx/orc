# e2e/

End-to-end tests with **Playwright against the real localhost web build** (Chromium), the real
daemon, and a `fake-agent` fleet — sidestepping the macOS Tauri-WebDriver gap. A nightly,
non-blocking native-shell lane (`tauri-webdriver`/WebdriverIO) covers the Tauri shell separately.

Phase 0 ships one e2e: the walking skeleton (daemon boots → UI connects over WS → an idempotent
command round-trips → a `fake-agent`'s streamed output appears in the UI). Built in §6.
