// `Sidebar` — the desktop ~236px rail: the primary-nav destinations (Hub / Inbox)
// over the project→goal tree. Collapsible to a narrow icon rail via the ☰ toggle.
// Props-only: the nav items (label/icon/active/onSelect) and the collapse state come
// from the composition root. The project→goal tree itself is a Phase-5 surface — here
// it is a labelled placeholder (zero live data in 4a).

import { PanelLeft, PanelLeftClose } from "lucide-react";

import { cn } from "../cn";
import { Button } from "../components/Button";
import { Icon } from "../components/Icon";
import { Text } from "../components/Text";
import type { ShellNavItem } from "./types";

export type SidebarProps = {
  primaryNav: readonly ShellNavItem[];
  collapsed: boolean;
  onToggle: () => void;
  className?: string;
};

export function Sidebar({ primaryNav, collapsed, onToggle, className }: SidebarProps) {
  return (
    <aside
      aria-label="Primary navigation"
      className={cn(
        "flex shrink-0 flex-col border-r border-seam bg-surface-raised transition-[width]",
        collapsed ? "w-[52px]" : "w-[236px]",
        className,
      )}
    >
      <div className={cn("flex h-[46px] items-center gap-2 border-b border-seam px-2", collapsed ? "justify-center" : "justify-between")}>
        {!collapsed && (
          <Text variant="eyebrow" className="pl-1">
            Workspace
          </Text>
        )}
        <Button
          tone="quiet"
          aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          onPress={onToggle}
          className="px-1.5"
        >
          <Icon icon={collapsed ? PanelLeft : PanelLeftClose} size={16} />
        </Button>
      </div>

      <nav className="flex flex-col gap-0.5 p-2">
        {primaryNav.map((item) => (
          <Button
            key={item.key}
            tone="quiet"
            aria-label={item.label}
            aria-current={item.active ? "page" : undefined}
            onPress={item.onSelect}
            className={cn(
              "justify-start gap-2",
              collapsed && "justify-center px-1.5",
              item.active && "bg-surface-control text-ink",
            )}
          >
            {item.icon}
            {!collapsed && <span>{item.label}</span>}
          </Button>
        ))}
      </nav>

      {!collapsed && (
        <div className="mt-2 flex flex-col gap-1 px-3">
          <Text variant="eyebrow">Projects</Text>
          <Text variant="meta" treatment="ink-quaternary">
            The project and goal tree lands in Phase 5.
          </Text>
        </div>
      )}
    </aside>
  );
}
