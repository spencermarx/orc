// Layer: view — presentational React + the typed design vocabulary.
//
// BOUNDARY (dependency-cruiser-enforced): `view/**` imports only domain *types*
// (never domain logic, never the gateway, never `@tanstack/*`/`zustand`).
// Components are pure functions of props; data arrives via `hooks/` (3b). The cva
// variant vocabulary (`view/variants/`) is the typed, React-free design config.
//
// This change (3a) lands the props-only primitive set the prototype repeats, plus
// the Treatment→class resolvers (`roleClasses`/`treatmentToTone`), the glyph map,
// and `cn()`. The ANSI parser, the bead-card molecule, and the Dock wiring are 3b.

// The cva variant vocabulary (tones, surfaces).
export * from "./variants";

// className composition + the Treatment→class resolution (lives in view, not domain).
export { cn } from "./cn";
export { roleClasses, treatmentToTone, type RoleClasses } from "./roles";
export { conditionGlyph } from "./glyphs";

// The typography primitive — the single home for the semantic type roles.
export { Text, type TextProps, type TextVariant } from "./components/Text";

// Status atoms + surfaces.
export { Icon, type IconProps } from "./components/Icon";
export { Dot, type DotProps } from "./components/Dot";
export { LiveNub, type LiveNubProps } from "./components/LiveNub";
export { StatusChip, type StatusChipProps } from "./components/StatusChip";
export { Surface, type SurfaceProps } from "./components/Surface";
export { Card, type CardProps } from "./components/Card";
export { MetricCell, type MetricCellProps } from "./components/MetricCell";

// Buttons + orchestration affordances.
export { Button, buttonVariants, type ButtonProps, type ButtonTone } from "./components/Button";

// Inbox + lifecycle.
export { InboxRow, type InboxRowProps } from "./components/InboxRow";
export { LifecycleRail, type LifecycleRailProps } from "./components/LifecycleRail";

// The Composer keystone + the transcript/terminal surfaces.
export { Composer, type ComposerProps, type ComposerCallbacks } from "./components/Composer";
export {
  TerminalStream,
  type TerminalStreamProps,
  type StreamLine,
  type StreamSegment,
  type StreamEmphasis,
  type StreamTone,
  type StreamVariant,
} from "./components/TerminalStream";
export { CommandTrigger, type CommandTriggerProps } from "./components/CommandTrigger";
export { TurnEntry, type TurnEntryProps, type TurnAuthor } from "./components/TurnEntry";

// The bead mini-terminal card molecule (props-only; fed by the `useBeadCard` hook).
export {
  BeadCard,
  type BeadCardProps,
  type BeadCardVM,
  type LabeledTreatment,
} from "./components/BeadCard";

// The Project §13 surface molecules (props-only; fed by the `useProject`/`useGoals`/
// `useGoalHistory`/`useCost` hooks). Built Storybook-first (VR + axe) before wiring.
export {
  PhaseProgressUnderline,
  type PhaseProgressUnderlineProps,
} from "./components/PhaseProgressUnderline";
export { ActivityFeed, type ActivityFeedProps } from "./components/ActivityFeed";
export {
  GoalCard,
  type GoalCardProps,
  type GoalCardVM,
  type GoalCardVariant,
  type GoalCardFooterVM,
  type CostRollupVM,
} from "./components/GoalCard";
export {
  GoalHistoryTable,
  type GoalHistoryTableProps,
  type GoalHistoryRowVM,
} from "./components/GoalHistoryTable";
export { CostRollupPill, type CostRollupPillProps } from "./components/CostRollupPill";
export { RepoPathSubline, type RepoPathSublineProps } from "./components/RepoPathSubline";

// The §17.2 dependency-graph DAG (props-only; fed by the `useDependencyGraph` hook).
export {
  DependencyGraph,
  type DependencyGraphProps,
  type DependencyGraphVM,
  type DependencyNodeVM,
  type DependencyEdgeVM,
  type LegendItemVM,
} from "./components/DependencyGraph";

// The shell chrome (props-only) — the two LayoutShells + the region molecules. The
// composition root (the route root) resolves hooks into `ShellChrome` and renders one
// of the two shells (the matchMedia selector); these stay presentational.
export type { ShellChrome, BreadcrumbSegmentVM, ShellNavItem } from "./shell/types";
export { DesktopShell } from "./shell/DesktopShell";
export { MobileShell } from "./shell/MobileShell";
export { Sidebar, type SidebarProps } from "./shell/Sidebar";
export { TopBar, type TopBarProps } from "./shell/TopBar";
export { Breadcrumb, type BreadcrumbProps } from "./shell/Breadcrumb";
export {
  Dock,
  type DockProps,
  type DockVM,
  type DockBodyVM,
  type DockReachVM,
  type WarLogRowVM,
  type DockInboxRowVM,
} from "./shell/Dock";
export { BottomTabBar, type BottomTabBarProps } from "./shell/BottomTabBar";
export { CommandPalette, type CommandPaletteProps } from "./shell/CommandPalette";
export { PlaceholderMain, type PlaceholderMainProps } from "./shell/PlaceholderMain";

// The R9 resilience surfaces (props-only) — the degraded banner/overlay, the error
// boundary + its recoverable surface, and the toast queue.
export { ReconnectBanner, DisconnectedOverlay } from "./shell/DegradedShell";
export { ErrorBoundary, ErrorSurface, type ErrorBoundaryProps } from "./shell/ErrorBoundary";
export { Toaster, type ToasterProps, type ToastVM } from "./shell/Toaster";

// Phase-5 control primitives (change 1) — the cross-surface generic controls the
// operator surfaces compose on. Props-only, React-Aria-backed; built once before any
// surface wires them. Selection (value-swap vs panel-swap — two distinct primitives),
// overlays, the FormField family (validation state in, logic out), Table, and the
// Meter (the single audited green-discipline exception).
export {
  SegmentedControl,
  type SegmentedControlProps,
  type SegmentedOption,
} from "./components/SegmentedControl";
export { Tabs, type TabsProps, type TabSpec } from "./components/Tabs";
export { Modal, type ModalProps, type ModalPresentation } from "./components/Modal";
export { Popover, type PopoverProps, type PopoverPlacement } from "./components/Popover";
export { Field, type FieldProps, type FieldControlProps, type FieldValueProps } from "./components/Field";
export { TextInput, type TextInputProps } from "./components/TextInput";
export { TextArea, type TextAreaProps } from "./components/TextArea";
export { Toggle, type ToggleProps } from "./components/Toggle";
export { RadioRow, type RadioRowProps, type RadioRowOption } from "./components/RadioRow";
export { MoneyInput, type MoneyInputProps } from "./components/MoneyInput";
export { Slider, type SliderProps } from "./components/Slider";
export { Table, type TableProps, type TableColumn } from "./components/Table";
export { Meter, type MeterProps, type MeterTelemetry } from "./components/Meter";
