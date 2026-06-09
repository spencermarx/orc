# Research — Orc Frontend Stack & Architecture

> **Status:** Research recommendation. June 2026.
> **Scope:** Concrete frontend stack + architecture for the greenfield Orc desktop (Tauri 2) + mobile experience. React + Vite + Tailwind v4 + strong TypeScript, talking to a local long-running Rust daemon (`orcd`) over WebSocket.
> **Product constraints (from `Orc Design Specification.md`):** local-first single binary on localhost; harness-agnostic management surface (not a code editor); dense, keyboard-first desktop + a mobile triage companion; dark-first theming with light as a future invertible remap; live terminal streams + push-driven Inbox/War Log/Sessions; `@theme`-style design tokens already authored as CSS custom properties.

---

## 0. TL;DR recommended stack

| Concern | Choice | Major version (June 2026) |
|---|---|---|
| Build tool | **Vite** | 6.x |
| UI runtime | **React** | 19.x |
| Language | **TypeScript** strict, ESM only | 5.x |
| Router | **TanStack Router** (code/file-based, SPA mode, no SSR) | v1 (stable) |
| Server state + live data | **TanStack Query** + a thin WS subscription→cache bridge | `@tanstack/react-query` 5.10x |
| URL state | **TanStack Router search params** (validated) — no `nuqs` needed | v1 |
| Client/UI state | **Zustand** (global UI), local `useState`/`useReducer` first; **Jotai** only if atomic form/derived needs emerge | Zustand 5.x |
| Styling | **Tailwind CSS v4** via `@tailwindcss/vite`, CSS-first `@theme`, `cva` for variants | Tailwind 4.1.x |
| Desktop shell | **Tauri 2** | 2.9.x |
| Daemon transport | **Native browser `WebSocket`** to `ws://127.0.0.1:<port>` (request/response + subscriptions) — NOT Tauri IPC, NOT a sidecar in the canonical deployment | — |
| Daemon process | **Separately-managed external process** (not a Tauri sidecar in the canonical "one binary on localhost" model); optional sidecar wrapper only for a packaged-app convenience build | — |
| Mobile | **Same React+Vite+Tailwind codebase, responsive**, shipped via **Tauri 2 mobile** (iOS/Android) — with a fallback option to ship mobile as an installable web/PWA target against the daemon if Tauri-mobile dev-ex blocks | Tauri 2 mobile |
| Component test | **Vitest + React Testing Library** | Vitest 3.x |
| Component workshop + a11y | **Storybook 9** (Vitest addon + a11y/axe addon) | Storybook 9.x |
| E2E | **Playwright** against the dev web target; desktop-webview E2E via `tauri-driver` (Win/Linux CI only) + manual macOS smoke | Playwright 1.5x |

---

## 1. Router — TanStack Router (recommended) over React Router 7

**Recommendation: TanStack Router (v1, stable), code-first or file-based, SPA mode, no SSR.** Confidence: **High**.

### Why
- **Best-in-class type safety, which is a hard project requirement.** TanStack Router infers the *entire* route tree: link to a non-existent route or omit a required param and the build fails. Params, search params, loader data, and route context are all fully typed with no casting. This directly serves the CLAUDE.md "strongest, sharpest, clearest typing possible" mandate. [tanstack.com/router/comparison]
- **First-class, validated, type-safe search params.** Orc's surfaces are deeply URL-stateful: Inbox filters (Active/History), Goal sub-surface toggles (Bento ⇄ Graph), Session Engineer/Reviewer swap, command-palette deep links. TanStack Router treats search params as validated first-class state with custom parse/serialize and structural-sharing immutability — this *replaces* a separate URL-state lib like `nuqs`. React Router v7 (SPA mode) requires manual casting for search params. [tanstack.com/router/comparison]
- **SWR loader caching + route context** compose cleanly with TanStack Query (shared author, documented integration pattern: loaders call `queryClient.ensureQueryData`). [tanstack.com/router/comparison]
- **Built-in devtools**, route mount/transition/unmount events (useful for tearing down per-route WS subscriptions), and async/element-level scroll restoration (terminal streams, War Log). [tanstack.com/router/comparison]
- **We do not need SSR.** Orc is a localhost SPA inside a webview — React Router 7's headline advantage (the Remix merge: SSR, server functions, full-stack) is irrelevant here. TanStack Start (the SSR meta-framework) is explicitly not needed.

### Trade-offs / risks
- React Router 7 has **narrowed the gap** on data loading and basic type safety and is the more battle-worn default; if the team already has deep RRv7 muscle memory, the productivity delta is small. [pkgpulse, bswen]
- TanStack Router's "everything is typed" generates a `routeTree.gen.ts`; large route trees add a codegen step to the dev/build loop (handled by the Vite plugin). Manageable, but it is a moving part.
- Net: for a multi-surface, URL-state-heavy, type-safety-mandated app, TanStack Router's advantages are exactly the ones Orc needs.

---

## 2. Server state, live data, and client/UI state

### 2.1 Server state — TanStack Query (recommended). Confidence: **High**.
`@tanstack/react-query` 5.10x is the standard async/server-state layer. v5 unified the API to a single options object, renamed `cacheTime`→`gcTime`, made Suspense stable, and added `queryOptions()` for type-safe shared query definitions and type-safe `getQueryData`. Use `queryOptions()` everywhere so query keys + result types are defined once and shared between hooks, router loaders, and imperative cache writes. [tanstack.com/query, migrating-to-v5]

### 2.2 Live data — a thin WebSocket → Query-cache bridge (recommended). Confidence: **High**.
The daemon pushes events over one persistent WS. The established TanStack Query real-time pattern is **two complementary mechanisms**, chosen per event:
- **Direct cache writes** with `queryClient.setQueryData(key, updater)` for incremental, self-contained payloads (a new Inbox condition, a War Log line, a session stream chunk, a bead status flip). This is the same shape as a mutation response and avoids a refetch round-trip. [logrocket, leapcell]
- **Targeted invalidation** with `queryClient.invalidateQueries({ queryKey })` when a push implies derived/aggregate data is now stale (e.g. fleet metrics, spend-vs-cap, goal phase progress) — let Query refetch the canonical value rather than recompute client-side. [tanstack.com/query invalidation]

**Architecture for live-updating lists (Inbox, War Log, Sessions).** Model each list as a normalized Query whose `queryKey` encodes its filter (e.g. `['inbox', { scope, status }]`). A single `WsClient` owns the socket; on each typed server event it dispatches to a small registry of handlers that translate the event into `setQueryData`/`invalidateQueries`. Keep the socket *outside* React (a module singleton) and only bridge into Query — components never touch the socket directly; they just `useQuery`. This keeps lists declarative, auto-clearing (Inbox), append-only (War Log), and tail-following (Session stream) with no bespoke component state. Wire connect/reconnect/backoff + `onReconnect → invalidate-all-live-queries` so a dropped socket self-heals to truth. Use TanStack Router's route unmount events to scope per-session-stream subscriptions.

**Wire-type discipline (CLAUDE.md mandate).** Mirror the Rust↔TS event union: Rust `#[serde(tag="type", rename_all="snake_case")]` enum ↔ a TS discriminated union on the same `type` tag, so the WS handler `switch` is exhaustive with a `never` default. This is the load-bearing contract; generate or hand-mirror it, never a stringly-typed blob.

### 2.3 Client / UI state — Zustand (recommended), local state first. Confidence: **Medium-High**.
The consensus 2026 split is **TanStack Query for server state, Zustand for global client state, URL for navigational state** (here: TanStack Router search params, not `nuqs`). [dev.to state-2026, syncfusion]
- **Zustand 5.x** for the small amount of genuinely-global ephemeral UI state: command-palette open/registry, sidebar/dock collapse, "reach" target (talking-to node), theme, active layout. Single store, minimal ceremony, ~tiny bundle. [betterstack]
- **Prefer `useState`/`useReducer`** for component-local state; do not hoist to Zustand speculatively (no premature abstraction — CLAUDE.md).
- **Jotai** is *not* adopted up front. Reach for it only if a concrete need for atomic, highly-granular derived state appears (e.g. a complex co-planning form or the dependency-graph editor) where atom-level re-render isolation measurably wins. [jotai comparison, dev.to]
- **Redux Toolkit is not recommended** — its strengths (strict large-team patterns, time-travel) don't match a small, opinionated, type-first codebase; it's the heaviest option on bundle and ceremony. [betterstack, dailydevpost]

---

## 3. Tauri 2 — how the UI talks to the external daemon

**Recommendation: the webview UI talks to `orcd` over a native browser `WebSocket` to `ws://127.0.0.1:<port>`, for both request/response and push subscriptions. The daemon is a separately-managed long-running process, not a Tauri sidecar in the canonical deployment. Do NOT route daemon traffic through Tauri IPC/commands. Do NOT use Tauri events as the daemon bus.** Confidence: **High**.

### WebSocket vs Tauri IPC vs sidecar
- **Tauri's own guidance for long-lived external processes is to use a localhost server / sockets, and the community consensus specifically recommends WebSocket** — "for long-running sidecars specifically, WebSocket is recommended because it gives you the option later to connect to it as well with your frontend." There is "no magical IPC with a sidecar — it's literally another binary running on your computer," so normal IPC limitations apply. [v2.tauri.app/develop/sidecar, tauri discussions #4331, #4492]
- **Tauri IPC `invoke`/commands are the wrong tool here.** They bridge webview↔*Rust-in-the-app-process*; they cannot reach a separate daemon process without the Rust side itself proxying to the daemon — pure overhead and an extra serialization hop. Orc's product model is "single binary on localhost" that the UI (and, in principle, any client) speaks to directly. A direct WS is the simplest correct boundary.
- **Tauri events are for app↔webview signaling, not a cross-binary bus.** Use them only for Tauri-shell concerns (window/menu/lifecycle), not for daemon data.

### Native `WebSocket` vs `tauri-plugin-websocket`
Use the **native browser `WebSocket`** API. The plugin (`tauri-plugin-websocket`) exists mainly to bypass CORS or to terminate TLS/handle the socket in Rust — none of which apply to a same-machine `ws://127.0.0.1` connection. Native WS is simpler, runs identically in the desktop webview and a plain browser/PWA (important for the mobile fallback), and keeps the daemon contract transport-agnostic. The plugin would also route through Tauri IPC, reintroducing the hop we're avoiding. [v2.tauri.app/plugin/websocket, tauri discussions #10917]

### Security — CSP + capabilities
- **CSP `connect-src`:** Tauri restricts CSP for the webview; you must explicitly allow the daemon origin. Add the loopback WS scheme to `connect-src`, e.g. `connect-src ipc: http://ipc.localhost ws://127.0.0.1:* http://127.0.0.1:*` (keep `ipc:` for Tauri's own bridge; widen only to loopback, never `*`). Make it as restrictive as possible. [v2.tauri.app/security/csp]
- **HTTPS↔WS caveat:** a page loaded over `https://` cannot open an insecure `ws://`. Tauri's webview serves the app over a custom/`tauri://`-class scheme (not `https`), so loopback `ws://` is permitted; verify on each target (notably iOS WKWebView) and be ready to run the daemon's WS over `wss://` with a local cert if a target enforces secure-context rules. [tauri issue #7701]
- **Capabilities:** keep the capabilities set minimal — since daemon traffic is native WS (not a plugin), you do not enable WS-plugin commands at all. Define capability files per-window in `src-tauri/capabilities/` and reference by identifier; grant only the shell/dialog/notification/window permissions actually used. [v2.tauri.app/security/capabilities]

### Should the daemon ship as a Tauri sidecar?
- **Canonical model: no.** `orcd` is the product's long-running local service; users may run it headless, attach multiple clients, or run it under their own supervisor. Bundling it as a sidecar (`externalBin`, started/stopped with the window) would couple daemon lifecycle to one desktop window and contradict the "single binary on localhost, harness-agnostic management surface" design. Ship `orcd` as a normally-installed binary the UI discovers/connects to.
- **Optional convenience:** a packaged "batteries-included" desktop build *may* embed `orcd` as a sidecar (`externalBin` + `app.shell().sidecar().spawn()`) purely to auto-start it for non-technical users, then connect over the same loopback WS. This is an additive packaging variant, not the transport — the UI↔daemon contract is unchanged. [v2.tauri.app/develop/sidecar]

---

## 4. Mobile — Tauri 2 mobile (one codebase), with a PWA fallback

**Recommendation: target one responsive React+Vite+Tailwind codebase; ship mobile via Tauri 2 mobile (iOS/Android) sharing the same web frontend; keep an installable web/PWA target as a low-cost fallback if Tauri-mobile dev-ex or CI blocks.** Confidence: **Medium**.

### State of Tauri 2 mobile (June 2026)
- Tauri 2 has been **stable since Oct 2024** (line at 2.9.x) and explicitly supports a **single codebase targeting desktop + iOS + Android** from the same Rust core; you "bring your existing desktop implementation and port it to mobile." [v2.tauri.app/blog/tauri-20]
- **But mobile is younger than desktop.** Official and community sources agree it's production-*capable* for "straightforward apps (forms, content readers, productivity tools)" — which is exactly the mobile thesis in the design spec (§29.1: a *command-and-triage companion*, not a workstation). Caveats: not all desktop plugins are ported to mobile; WebView behavior/release cadence differs per platform (WKWebView on iOS, system Chromium WebView on Android); and **`tauri-action` mobile CI is still in progress** — expect to script signing/build yourself for now. [viadreams, codercops, tauri prerequisites]
- Mobile plugins cover the capabilities Orc's mobile actually needs: **push notifications, haptics, biometric auth, share** — all present. [codercops]

### Why one codebase fits
The design spec already commits to "one design system, two form factors" with a 1:1 desktop↔mobile parity matrix (§29.13) and a deliberately *read-optimized, triage-first* mobile scope (no multi-pane, no deep authoring). That is precisely the class of app Tauri-mobile handles well today. Tailwind v4 responsive utilities + the shared `@theme` tokens make the re-composition (bottom tab bar, pull-up conversation sheet, stacked cards, horizontal lifecycle rail) a layout concern, not a second app. The mobile UI connects to `orcd` over the same loopback/remote WS contract (on a phone, the daemon is remote, not localhost — so the daemon must support an authenticated remote WS endpoint; capture this as an Open Question).

### Risks / why the fallback
- Tauri-mobile signing/CI immaturity and per-WebView rendering drift mean a real device test matrix is mandatory before committing the roadmap. [codercops, viadreams]
- The **mobile-to-remote-daemon connection** (a phone is not on `localhost`) needs an auth + transport story (token + `wss://`, or tunnel) that desktop-localhost doesn't. This is a product/security design item, independent of Tauri.
- **Fallback:** because the frontend is a plain Vite SPA speaking WS, the same bundle can be served as an **installable PWA** to mobile browsers with near-zero extra work — a safe hedge if Tauri-mobile blocks shipping. iOS PWA push/limitations would then apply.

---

## 5. Tailwind v4 + component architecture

**Recommendation: Tailwind CSS v4.1.x via the first-party `@tailwindcss/vite` plugin, CSS-first `@theme` tokens, `cva` for variants, `@custom-variant` class-based dark mode, Kent-Dodds-style compound/composable primitives with strong typing.** Confidence: **High**.

### Setup (Vite/Tauri)
Tailwind v4 ships a **first-party Vite plugin** — the recommended integration: install `tailwindcss` + `@tailwindcss/vite`, add `tailwindcss()` to `vite.config.ts` plugins, and a single `@import "tailwindcss";` in the root CSS. No `tailwind.config.js`, no `@tailwind` directives, no PostCSS. Builds are ~5x faster (full) / 100x (incremental); content auto-detected. Works inside the Tauri webview with no special config (it's just CSS the webview loads). [tailwindcss.com/blog/tailwindcss-v4, npm @tailwindcss/vite]

### `@theme` token system
v4 is **CSS-first**: design tokens are declared in `@theme { … }` and become **both CSS custom properties and utility generators** — defining `--color-orc-green: #5bd06b` yields `bg-orc-green`, `text-orc-green`, `ring-orc-green`, etc., automatically, and the raw `var(--color-orc-green)` is available at runtime. [tailwindcss.com/docs/theme]
This is a near-mechanical port of the existing `hifi.css` `:root` tokens (surfaces `--paper/--paper2/--white/--raise`, seams `--stroke*`, text ramp `--ink…--ink4`, accent `--green/--acc2`, status `--amber/--red/--blue`, type `--sans/--mono`) into `@theme`. The spec's "light is an invertible remap, not a redesign" maps directly to overriding the same token names under the dark/light variant.

### Light/dark theming
Dark-first today; light is a future deliverable. v4 requires **explicit dark-variant declaration** — use `@custom-variant dark (&:where(.dark, .dark *));` and toggle a `.dark` class on the root (the app is dark-by-default; light is the override). Theme values are remapped by redefining the token custom properties under the active class, so components never change — only token values do. [medium balpetek dark-mode fix, dev.to tailwind-scale]

### `cva` for variants
Use **`class-variance-authority`** to express component variants (base classes + `variants` + `defaultVariants` + `compoundVariants`), exporting a typed `xVariants` and deriving prop types via `VariantProps<typeof xVariants>`. Pair with `tailwind-merge` (and a `cn()` helper) to resolve class conflicts. This is the standard scalable pattern and gives strongly-typed variant props (no stringly-typed `variant` blobs). [dev.to tailwind-scale]

### Component architecture (Kent C. Dodds)
- **Primitives + compound components:** build low-level primitives (Button, Surface/Panel, Seam/Divider, StatusDot, TintedChip, KbdTrigger, TerminalBlock) and compose higher surfaces (InboxRow, BeadCard, LifecycleRail) from them. Use the **compound-component pattern** (e.g. `<Composer>`, `<Composer.Status>`, `<Composer.Send>`) with shared context for cohesive multi-part widgets like the state-driven Composer and the conversation Dock/Sheet.
- **Composition over configuration:** prefer `children`/slots and `asChild`-style polymorphism over ballooning prop matrices.
- **Strong typing:** discriminated-union prop types for stateful widgets (e.g. composer state `stopped | live | reaching`), `VariantProps` for visual variants, branded ids for `BeadId`/`GoalId`/`ProjectId`. No `any`. (Consider Radix primitives or React Aria for accessible behavior under the custom Tailwind skin — but build the visual layer ourselves per the anti-slop hard rules; do not adopt shadcn wholesale, since Orc's visual language is bespoke.)

---

## 6. Frontend testing substrate

**Recommendation: Vitest + React Testing Library (component/behavior), Storybook 9 with the Vitest addon + a11y(axe) addon (workshop + a11y + interaction/visual), Playwright for E2E — run E2E against the dev *web* target as the primary lane, and use `tauri-driver` for real-webview desktop E2E on Windows/Linux CI only, with manual macOS smoke.** Confidence: **High on web/component lanes; Medium on desktop-webview E2E (platform-constrained).**

### Component / behavior — Vitest + RTL
**Vitest 3.x + React Testing Library**, classical (Detroit) style per CLAUDE.md: test observable behavior through the public component surface with real collaborators, mock only true out-of-process externals (here: the WS client / daemon). Vitest is the de-facto Jest successor and the runner Storybook 9 builds on. [storybook component-test blog]

### Workshop + a11y — Storybook 9
**Storybook 9** consolidates interaction tests, **accessibility tests (axe-core via the a11y addon, redesigned A11y panel)**, visual tests, and coverage, and is **powered by the Vitest addon** — stories run as Vitest tests in CI without launching Storybook, alongside unit tests. The a11y addon integrates with the Vitest addon so axe runs with component tests. For complex widgets also assert with **`vitest-axe`** directly. [storybook accessibility-testing, vitest-addon, dev.to a11y]

### E2E — Playwright + the Tauri webview reality (the real constraint)
This is the area with genuine 2026 limitations — call it out explicitly:
- **Tauri does not use one engine across platforms:** WebView2 (Chromium) on Windows, **WKWebView (WebKit) on macOS**, WebKitGTK on Linux. [tauri webview-versions]
- **Standard Playwright drives Chromium via CDP, which only the Windows WebView2 target exposes.** Plain Playntwright-against-the-real-webview is *not possible on macOS or Linux*. [zudo playwright-engine-pitfall]
- **Tauri's official E2E path is WebDriver via `tauri-driver`, which supports only Windows and Linux** — **macOS has no Apple WKWebView WebDriver**, so official desktop E2E excludes macOS. [v2.tauri.app/develop/tests/webdriver]
- **2026 workarounds exist but are young/third-party:** community projects (`tauri-webdriver` for macOS WKWebView, a `tauri-plugin-playwright` embedding a control server that drives the real native webview with a Playwright-compatible API, and `tauri-pilot` over a Unix socket). Treat as evaluate-then-adopt, not load-bearing. [danielraffel tauri-webdriver, lib.rs tauri-plugin-playwright, dev.to tauri-pilot CLI]

**Pragmatic strategy:** Because the frontend is a transport-agnostic Vite SPA, run the bulk of **Playwright E2E against the browser-served dev build** (Chromium) talking to a real or stubbed `orcd` over WS — fast, deterministic, full coverage of flows. Reserve **real-webview E2E to `tauri-driver` on Windows/Linux CI** for shell-integration smoke (window, deep-link, capability boundaries). Cover **macOS desktop manually** (and optionally trial `tauri-webdriver`/`tauri-pilot`). This keeps coverage high while respecting the macOS WKWebView gap.

---

## 7. Open questions / risks to resolve before build

1. **Daemon WS protocol shape** — define the typed request/response + event-subscription envelope (correlation ids, subscribe/unsubscribe, snapshot-then-delta for lists, reconnect/resume semantics). This is the load-bearing Rust↔TS discriminated-union contract.
2. **Mobile→remote-daemon connectivity** — a phone isn't on localhost. Decide auth + transport (`wss://` + token, tunnel, or LAN discovery) and whether mobile is "remote control of my desktop daemon" vs a hosted daemon. Gates the §4 mobile call.
3. **Tauri-mobile go/no-go gate** — prototype iOS+Android signing, push, WKWebView/Android-WebView rendering of the dense UI, and CI (still maturing) before committing; PWA fallback is the hedge.
4. **macOS desktop E2E** — accept manual smoke at launch, or invest in `tauri-webdriver`/`tauri-pilot` and own the maintenance.
5. **Accessible-behavior primitives** — decide Radix UI vs React Aria (vs hand-rolled) for menus/dialogs/popovers under the bespoke Tailwind skin; do not pull in shadcn wholesale (visual language is custom).
6. **`@theme` light-mode token set** — author the inverted token values when light mode is scheduled; components should need zero changes.

---

## 8. Citations

- TanStack Router comparison (type-safety, search params, loaders, devtools): https://tanstack.com/router/latest/docs/comparison
- TanStack Router file-based routing / type safety: https://tanstack.com/router/latest
- TanStack Start vs Next.js vs React Router (SSR/full-stack framing): https://tanstack.com/start/latest/docs/framework/react/comparison
- React Router v7 vs TanStack Router (gap narrowed, 2026): https://www.pkgpulse.com/blog/tanstack-router-vs-react-router-v7-2026
- Migrate-or-not RRv7 vs TanStack (2026): https://docs.bswen.com/blog/2026-03-11-react-router-vs-tanstack-router/
- TanStack Query overview / latest: https://tanstack.com/query/latest
- TanStack Query v5 migration (gcTime, queryOptions, suspense): https://tanstack.com/query/latest/docs/framework/react/guides/migrating-to-v5
- TanStack Query invalidation guide: https://tanstack.com/query/v5/docs/framework/react/guides/query-invalidation
- TanStack Query + WebSockets real-time pattern (setQueryData/invalidate): https://blog.logrocket.com/tanstack-query-websockets-real-time-react-data-fetching/
- Advanced TanStack Query (optimistic, pagination, WS): https://leapcell.io/blog/advanced-data-fetching-with-tanstack-query-optimistic-updates-pagination-and-websocket-integration
- State management 2026 (Query+Zustand+URL split): https://dev.to/jsgurujobs/state-management-in-2026-zustand-vs-jotai-vs-redux-toolkit-vs-signals-2gge
- Zustand vs Redux Toolkit vs Jotai: https://betterstack.com/community/guides/scaling-nodejs/zustand-vs-redux-toolkit-vs-jotai/
- Jotai comparison (atoms vs store): https://jotai.org/docs/basics/comparison
- React state tools 2026: https://www.syncfusion.com/blogs/post/react-state-management-libraries
- Tauri 2.0 stable / desktop+mobile single codebase: https://v2.tauri.app/blog/tauri-20/
- Tauri prerequisites (mobile targets/versions): https://v2.tauri.app/start/prerequisites/
- Tauri sidecar / embedding external binaries: https://v2.tauri.app/develop/sidecar/
- Tauri "sidecar or not?" discussion (WS for long-running): https://github.com/orgs/tauri-apps/discussions/4331
- Tauri "emitting events from a server in a sidecar" (cross-binary WS bus): https://github.com/orgs/tauri-apps/discussions/4492
- Tauri CSP (connect-src, restrictions): https://v2.tauri.app/security/csp/
- Tauri capabilities: https://v2.tauri.app/security/capabilities/
- Tauri WebSocket plugin (when to use vs native): https://v2.tauri.app/plugin/websocket/
- Tauri WS plugin use-case discussion: https://github.com/orgs/tauri-apps/discussions/10917
- Tauri HTTPS→insecure-WS limitation: https://github.com/tauri-apps/tauri/issues/7701
- Tauri webview versions (per-platform engines): https://v2.tauri.app/reference/webview-versions/
- Tauri mobile maturity 2026: https://www.codercops.com/blog/tauri-2-desktop-mobile-apps-rust-web-2026
- Tauri iOS support 2026: https://viadreams.cc/en/blog/tauri-guide/
- Tailwind CSS v4 release (Vite plugin, perf, CSS-first): https://tailwindcss.com/blog/tailwindcss-v4
- Tailwind v4 theme variables (@theme tokens): https://tailwindcss.com/docs/theme
- @tailwindcss/vite (npm): https://www.npmjs.com/package/@tailwindcss/vite
- Tailwind scale patterns (CVA, tokens, dark mode, component arch): https://dev.to/whoffagents/tailwind-css-patterns-that-scale-cva-design-tokens-dark-mode-and-component-architecture-25d4
- Tailwind v4 dark mode fix (@custom-variant): https://medium.com/@balpetekserhat/how-i-fixed-tailwind-css-v4-dark-mode-not-working-in-a-vite-react-project-d7f0b3a31184
- Tailwind v4 + Vite CSS-first @theme tutorial: https://nerdleveltech.com/tailwind-v4-vite-css-first-theme-config-tutorial
- Storybook 9 component test (Vitest): https://storybook.js.org/blog/component-test-with-storybook-and-vitest/
- Storybook accessibility tests (axe-core, A11y panel): https://storybook.js.org/docs/writing-tests/accessibility-testing
- Storybook Vitest addon: https://storybook.js.org/docs/writing-tests/integrations/vitest-addon
- vitest-axe matcher: https://github.com/chaance/vitest-axe
- Tauri WebDriver testing (Win/Linux only): https://v2.tauri.app/develop/tests/webdriver/
- Playwright/WebKit engine mismatch on Tauri: https://takazudomodular.com/pj/zudo-tauri/docs/frontend/playwright-engine-pitfall/
- macOS WKWebView WebDriver (community): https://danielraffel.me/2026/02/14/i-built-a-webdriver-for-wkwebview-tauri-apps-on-macos/
- tauri-webdriver (macOS): https://github.com/danielraffel/tauri-webdriver
- tauri-plugin-playwright (control-server approach): https://lib.rs/crates/tauri-plugin-playwright
