// Layer: hooks — the React state-binding layer (view ⇄ domain/gateway glue).
//
// BOUNDARY: `hooks/**` may use `react`, `@tanstack/*`, the gateway, and domain
// logic; it owns subscriptions and derived state and exposes plain view-models to
// the `view/` layer. No JSX/rendering here. Populated in changes 2–3.
//
// Seed export so the folder is non-empty and the path alias resolves.
export const HOOKS_LAYER = "hooks" as const;
