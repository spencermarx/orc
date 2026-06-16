// The ephemeral shell store — the pure, framework-agnostic core (the same shape the
// gateway exposes: `subscribe`/`getSnapshot` + a typed discriminated mutator set).
// Lives in a `.ts` file (no JSX) so it stays React-free, mirroring `gateway.ts`; the
// React bindings (provider + selector hooks) are in `shell-store.tsx`. **NOT Zustand**
// (ADR-019's single store idiom). It holds only the ephemeral UI-chrome state —
// routing state stays in the router, never duplicated here.

import type { EntityRef } from "@orc/protocol";

/** The bead-screen view mode (bento cards ⇄ dependency graph) — Phase-5 toggles it. */
export type BeadView = "Bento" | "Graph";

/** A transient shell notification (the toast queue; the Rejected-toast lands in 4b). */
export type Toast = {
  id: string;
  tone: "info" | "success" | "error";
  message: string;
};

/** The ephemeral UI-chrome state — strongly typed, illegal states unrepresentable. */
export type ShellState = {
  sidebarCollapsed: boolean;
  dockOpen: boolean;
  dockCollapsed: boolean;
  reachTarget: EntityRef | null;
  beadView: BeadView;
  paletteOpen: boolean;
  toasts: readonly Toast[];
};

export const INITIAL_SHELL_STATE: ShellState = {
  sidebarCollapsed: false,
  dockOpen: true,
  dockCollapsed: false,
  reachTarget: null,
  beadView: "Bento",
  paletteOpen: false,
  toasts: [],
};

/** The discriminated mutator set — every chrome transition is one typed action. */
export type ShellAction =
  | { type: "toggleSidebar" }
  | { type: "setSidebarCollapsed"; collapsed: boolean }
  | { type: "setDockOpen"; open: boolean }
  | { type: "setDockCollapsed"; collapsed: boolean }
  | { type: "setReachTarget"; target: EntityRef | null }
  | { type: "setBeadView"; view: BeadView }
  | { type: "setPaletteOpen"; open: boolean }
  | { type: "pushToast"; toast: Toast }
  | { type: "dismissToast"; id: string };

/** The pure reducer — returns the SAME reference when nothing changes (no spurious notify). */
export function reduceShell(state: ShellState, action: ShellAction): ShellState {
  switch (action.type) {
    case "toggleSidebar":
      return { ...state, sidebarCollapsed: !state.sidebarCollapsed };
    case "setSidebarCollapsed":
      return state.sidebarCollapsed === action.collapsed
        ? state
        : { ...state, sidebarCollapsed: action.collapsed };
    case "setDockOpen":
      return state.dockOpen === action.open ? state : { ...state, dockOpen: action.open };
    case "setDockCollapsed":
      return state.dockCollapsed === action.collapsed
        ? state
        : { ...state, dockCollapsed: action.collapsed };
    case "setReachTarget":
      return state.reachTarget === action.target ? state : { ...state, reachTarget: action.target };
    case "setBeadView":
      return state.beadView === action.view ? state : { ...state, beadView: action.view };
    case "setPaletteOpen":
      return state.paletteOpen === action.open ? state : { ...state, paletteOpen: action.open };
    case "pushToast":
      return { ...state, toasts: [...state.toasts, action.toast] };
    case "dismissToast": {
      const toasts = state.toasts.filter((t) => t.id !== action.id);
      return toasts.length === state.toasts.length ? state : { ...state, toasts };
    }
    default: {
      const _never: never = action;
      return _never;
    }
  }
}

/** The external store — the same `subscribe`/`getSnapshot` contract the gateway exposes. */
export class ShellStore {
  #state: ShellState;
  readonly #listeners = new Set<() => void>();

  constructor(initial: Partial<ShellState> = {}) {
    this.#state = { ...INITIAL_SHELL_STATE, ...initial };
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly getSnapshot = (): ShellState => this.#state;

  readonly dispatch = (action: ShellAction): void => {
    const next = reduceShell(this.#state, action);
    if (next === this.#state) return;
    this.#state = next;
    for (const listener of this.#listeners) listener();
  };
}
