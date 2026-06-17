// Storybook fixture (NOT shipped) — a representative `ShellChrome` for the shell VR
// stories. Lives under `__fixtures__` so it is excluded from tsc/eslint/dep-cruiser;
// imported only by `*.stories.tsx`. Builds a deep-node breadcrumb + the primary nav so
// the chrome renders a realistic, deterministic frame.

import { House, Inbox } from "lucide-react";

import { Icon } from "../../components/Icon";
import { PlaceholderMain } from "../PlaceholderMain";
import type { ShellChrome } from "../types";
import { ORCHESTRATOR } from "./dock";

const noop = () => {};

export function makeChrome(overrides: Partial<ShellChrome> = {}): ShellChrome {
  return {
    segments: [
      { label: "Workspace", id: null, isCurrent: false, onSelect: noop },
      { label: "Project", id: "atlas", isCurrent: false, onSelect: noop },
      { label: "Goal", id: "parser", isCurrent: false, onSelect: noop },
      { label: "Bead", id: "lexer", isCurrent: true },
    ],
    primaryNav: [
      { key: "hub", label: "Hub", icon: <Icon icon={House} size={16} />, active: false, onSelect: noop },
      { key: "inbox", label: "Inbox", icon: <Icon icon={Inbox} size={16} />, active: true, onSelect: noop },
    ],
    connectionLabel: "connected",
    connected: true,
    liveCount: 3,
    sidebarCollapsed: false,
    onToggleSidebar: noop,
    onOpenPalette: noop,
    dockOpen: true,
    dock: ORCHESTRATOR,
    main: (
      <PlaceholderMain
        title="Session"
        id="lexer"
        detail="The bead's live agent session — transcript + Composer (live in change 4b)."
        testid="story-main"
      />
    ),
    ...overrides,
  };
}
