# app/

The Orc web UI: a React + Vite + TanStack Router/Query + Zustand single-page app, styled with
Tailwind v4 (`@theme` tokens + `cva` variants, no raw CSS). It connects to the daemon over a single
localhost WebSocket and renders typed projections.

**Layered architecture (render strictly separated from logic):** presentational components (pure
functions of props) / hooks (state, effects, subscriptions) / plain-TS domain (entities, status &
condition logic) / data-access gateways (the WS client + anti-corruption adapters over the wire
`@orc/protocol` types). Shared presentational components are verified in Storybook before being
wired to live data.

Phase 0 ships only the walking skeleton's single streamed pane (no product surface). The design
system, operator surfaces, and the two responsive `LayoutShell`s land in Phases 4–5. The Vite app,
WS client, and the streamed-pane view are built in Phase 0 §6.
