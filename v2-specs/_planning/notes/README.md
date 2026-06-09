# Orc Rewrite — Research Notes Index

Greenfield, direct-cutover rewrite. These notes were captured by a parallel research fleet
and are the evidence base for `../orc-rewrite-high-level-plan.md`.

> Pure greenfield: none of these notes consult or reuse the prior Rust/desktop rewrite
> (parked, inert, on branch `recovery/orcd-prior-rewrite`). The shipped v1 bash CLI is mapped
> only for **product semantics** (what Orc must do), never for implementation approach.

## Track 1 — Future direction (the north star)
- [`fd-1-design-narrative.md`](fd-1-design-narrative.md) — the authoritative design spec: vision, domain vocabulary, surface inventory, lifecycle, conditions, autonomy, health, cost.
- [`fd-2-desktop-mockups.md`](fd-2-desktop-mockups.md) — 16 desktop screens catalogued; the 3-zone shell, navigation model, design language.
- [`fd-3-mobile-mockups.md`](fd-3-mobile-mockups.md) — 15 mobile screens; bottom-tab IA, conversation bar↔sheet, Inbox-as-hero, 1:1 parity.
- [`fd-4-workspace-and-tailwind.md`](fd-4-workspace-and-tailwind.md) — design-workspace component inventory + the full design-token set + the CSS→Tailwind v4 port plan.

## Track 2 — Current v1 product semantics (what must survive the rewrite)
- [`v1-1-cli-mechanics.md`](v1-1-cli-mechanics.md) — orchestration mechanics + the three state primitives + the domain state machine; domain-essential vs implementation-incidental.
- [`v1-2-domain-config.md`](v1-2-domain-config.md) — agent hierarchy, slash-command lifecycle, and the full config-as-NL-hooks schema.

## Track 3 — Technical hardening research
- [`r-cc-claude-interactive.md`](r-cc-claude-interactive.md) — Claude Code interactive control: the `-p`/headless reality, session/resume, hooks, stream-json, state detection, SDK trade-offs.
- [`r-tmux-multiplexing.md`](r-tmux-multiplexing.md) — empirically-validated tmux multiplexing: bracketed-paste input, capture/pipe/control-mode reading, death/idle primitives, daemon-restart survival.
- [`r-fe-frontend-stack.md`](r-fe-frontend-stack.md) — TanStack Router/Query + Zustand + Tailwind v4 + the localhost-WS transport + Tauri desktop/mobile + FE testing.
- [`r-be-backend-stack.md`](r-be-backend-stack.md) — fresh backend-language evaluation (Rust vs Bun/TS vs Go), SQLite/event-sourcing, Beads decision, deployment model.
- [`r-test-pyramid.md`](r-test-pyramid.md) — the Khorikov classical testing pyramid, the deterministic `fake-agent` CLI, Tauri/Playwright e2e on the web build, CI lanes.
