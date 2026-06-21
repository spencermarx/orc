// Layer: hooks — the React state-binding layer (view ⇄ domain/gateway glue).
//
// BOUNDARY: `hooks/**` may use `react`, the gateway, and domain logic; it owns
// subscriptions + derived state and exposes plain view-models to the `view/` layer.
// **No JSX/rendering of UI here** (the `GatewayProvider` is the lone context wiring),
// and **no `@tanstack/*` / `zustand`** — the gateway IS the store + fan-out +
// reconnect-resume, bridged via `useSyncExternalStore`. No non-trivial computation in
// hook bodies: every derivation delegates to `domain/` or the ANSI parser.

// The composition-root wiring + the one bridge.
export { GatewayProvider, useGateway } from "./gateway-context";
export { useProjection } from "./use-projection";

// The shell store (ephemeral UI-chrome state — `useSyncExternalStore`, NOT Zustand).
export {
  ShellStore,
  ShellStoreProvider,
  useShellStore,
  useShellState,
  useShellDispatch,
  reduceShell,
  INITIAL_SHELL_STATE,
  type ShellState,
  type ShellAction,
  type BeadView,
  type Toast,
} from "./shell-store";

// The shell selectors — the matchMedia viewport + the canonical breadcrumb VM.
export { useViewport, DESKTOP_QUERY, type Viewport } from "./use-viewport";
export { useBreadcrumbs, type BreadcrumbVM, type BreadcrumbSegment } from "./use-breadcrumbs";

// Mount-scoped subscription + standing point-query (+ single-slot read) + the typed
// connection status.
export { useTopic } from "./use-topic";
export { useQuery } from "./use-query";
export { useSlot } from "./use-slot";
export { useConnection } from "./use-connection";

// The Project §13 surface view-models (data, no JSX).
export { useProject } from "./use-project";
export { useGoals, type ProjectSurfaceState } from "./use-goals";
export { useGoalCard } from "./use-goal-card";
export { useGoalHistory } from "./use-goal-history";
export { useCost } from "./use-cost";

// Command intent (ULID-per-intent) + the read-your-writes outcome surface.
export { useCommand, useCommandResult, type UseCommand } from "./use-command";

// The R9 Rejected-toast seam (commandResults → the shell-store toast queue).
export { useRejectionToasts } from "./use-rejection-toasts";
export { useProtocolErrorToasts } from "./use-protocol-error-toasts";

// The "N live" count (runs in a live health state from the Fleet roster).
export { useLiveRunCount } from "./use-live-run-count";

// The pure ANSI/alt-screen parser (the `frontend-stream-parser` module).
export {
  createCarry,
  feed,
  render,
  parseAll,
  MAX_LINES,
  type Carry,
  type ParseOutput,
} from "./ansi/parser";

// The view-model hooks (all return data, no JSX).
export { useAgentStream, type AgentStream } from "./use-agent-stream";
export { useComposerState } from "./use-composer-state";
export { useDockSource } from "./use-dock-source";
export { useWarLog } from "./use-war-log";
export { useInbox, type InboxView } from "./use-inbox";
export { useDock } from "./use-dock";
export { useBeadCard } from "./use-bead-card";
export {
  useDependencyGraph,
  buildDependencyGraphVM,
  type UseDependencyGraph,
  type UseDependencyGraphOptions,
} from "./use-dependency-graph";

// The pure DAG layout (the §17.2 `frontend-dependency-graph` slot-math module).
export {
  layout,
  DEFAULT_SPACING,
  type Orientation,
  type DagNode,
  type DagEdge,
  type LayoutSpacing,
  type LayoutOptions,
  type PlacedNode,
  type PlacedEdge,
  type PositionedGraph,
} from "./dag/layout";
