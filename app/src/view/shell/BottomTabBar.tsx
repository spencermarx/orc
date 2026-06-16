// `BottomTabBar` — the mobile §29 bottom tab bar: the same primary-nav destinations
// the desktop sidebar carries, rendered as a thumb-reachable bottom strip. Props-only
// (the nav items come from the composition root); the active destination is marked.

import { cn } from "../cn";
import { Text } from "../components/Text";
import type { ShellNavItem } from "./types";

export type BottomTabBarProps = {
  primaryNav: readonly ShellNavItem[];
  className?: string;
};

export function BottomTabBar({ primaryNav, className }: BottomTabBarProps) {
  return (
    <nav
      aria-label="Primary navigation"
      className={cn(
        "flex shrink-0 items-stretch justify-around border-t border-seam bg-surface-raised",
        className,
      )}
    >
      {primaryNav.map((item) => (
        <button
          key={item.key}
          type="button"
          aria-label={item.label}
          aria-current={item.active ? "page" : undefined}
          onClick={item.onSelect}
          className={cn(
            "flex flex-1 flex-col items-center gap-1 py-2 outline-none transition-colors focus-visible:ring-2 focus-visible:ring-ring-focus",
            item.active ? "text-ink" : "text-ink-tertiary",
          )}
        >
          {item.icon}
          <Text variant="eyebrow" treatment={item.active ? "ink" : "ink-tertiary"}>
            {item.label}
          </Text>
        </button>
      ))}
    </nav>
  );
}
