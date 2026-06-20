// `Tabs` — a PANEL-swap control (React-Aria `tablist`/`tab`/`tabpanel`). Picking a
// tab swaps which *panel* is shown (Active/History, Document/Decisions). This is a
// DISTINCT primitive from `SegmentedControl` (P5-R11), which swaps a *value* (a
// `radiogroup`). They share the `segmented*` cva visuals but NOT the React-Aria base
// or the a11y role — merging them to match pixels would break keyboard semantics.
//
// Behavior via `useTabList`/`useTab`/`useTabPanel` (react-aria) + `useTabListState`
// (react-stately). Controlled: `selected` + `onSelect`. Presentational + props-only;
// the active panel's body arrives as `children(selectedKey)`.

import { useRef, type ReactNode } from "react";
import { Item } from "react-stately";
import { mergeProps, useFocusRing, useTabList, useTab, useTabPanel } from "react-aria";
import type { AriaTabListProps } from "react-aria";
import type { Node, TabListState } from "react-stately";
import { useTabListState } from "react-stately";

import { cn } from "../cn";
import { segmentedFocusRing, segmentedItem, segmentedTrack, type SegmentedSize } from "../variants";

/** One tab — a stable `id`, its visible `label`, and the panel body it reveals. */
export type TabSpec = {
  readonly id: string;
  readonly label: string;
  readonly content: ReactNode;
};

export type TabsProps = {
  /** The tabs, left→right. Each owns its panel body. */
  readonly tabs: readonly TabSpec[];
  /** The selected tab `id` (controlled). */
  readonly selected: string;
  /** Fires with the newly selected tab `id`. */
  readonly onSelect: (id: string) => void;
  /** Accessible name for the `tablist`. */
  readonly label: string;
  readonly size?: SegmentedSize;
  readonly className?: string;
};

function Tab({ item, state, size }: { item: Node<TabSpec>; state: TabListState<TabSpec>; size: SegmentedSize }) {
  const ref = useRef<HTMLDivElement>(null);
  const { tabProps, isSelected, isDisabled } = useTab({ key: item.key }, state, ref);
  // The ring rides the same `isFocusVisible` door as the SegmentedControl for one
  // consistent keyboard-focus treatment across the shared `segmented*` visuals.
  const { isFocusVisible, focusProps } = useFocusRing();
  return (
    <div
      {...mergeProps(tabProps, focusProps)}
      ref={ref}
      className={cn(
        segmentedItem({ size, selected: isSelected, disabled: isDisabled }),
        isFocusVisible && segmentedFocusRing,
      )}
    >
      {item.rendered}
    </div>
  );
}

function TabPanel({ state }: { state: TabListState<TabSpec> }) {
  const ref = useRef<HTMLDivElement>(null);
  const { tabPanelProps } = useTabPanel({}, state, ref);
  return (
    <div {...tabPanelProps} ref={ref} className="mt-3 outline-none">
      {state.selectedItem?.props.children}
    </div>
  );
}

export function Tabs({ tabs, selected, onSelect, label, size = "md", className }: TabsProps) {
  const ref = useRef<HTMLDivElement>(null);
  const ariaProps: AriaTabListProps<TabSpec> = {
    "aria-label": label,
    selectedKey: selected,
    // React-Aria's `Key` is `string | number`; `TabSpec["id"]` is `string` and a
    // tab's key always IS its `id`, so cast rather than `String(key)` to keep the
    // type-chain honest (matching `SegmentedControl`'s `next as T`).
    onSelectionChange: (key) => onSelect(key as TabSpec["id"]),
    items: tabs,
    // `title` is the tab label (`item.rendered`); the children are the panel body
    // (`state.selectedItem.props.children`) — the two are deliberately separate.
    children: (tab) => (
      <Item key={tab.id} title={tab.label}>
        {tab.content}
      </Item>
    ),
  };
  const state = useTabListState(ariaProps);
  const { tabListProps } = useTabList(ariaProps, state, ref);
  return (
    <div className={cn("flex flex-col", className)}>
      <div {...tabListProps} ref={ref} className={segmentedTrack({ size })}>
        {[...state.collection].map((item) => (
          <Tab key={item.key} item={item} state={state} size={size} />
        ))}
      </div>
      <TabPanel state={state} />
    </div>
  );
}
