import type { Meta, StoryObj } from "@storybook/react";

import { DependencyGraph } from "./DependencyGraph";
import {
  DIAMOND_VM,
  DISCONNECTED_VM,
  EMPTY_VM,
  FAN_OUT_VM,
  LINEAR_VM,
  MULTI_ROOT_VM,
  ROTATED_VM,
  STATUS_SPREAD_VM,
} from "./__fixtures__/dag-fixtures";

// The §17.2 dependency-graph DAG — rendered here from positioned VMs built through the
// SAME pure path the hook uses (`buildDependencyGraphVM` over fixture `QueryResults`), so
// the visual-regression baselines capture exactly what `useDependencyGraph` resolves. The
// layout is deterministic ⇒ the pixel baselines never flake. Status color rides the node
// **border only**; edges are the neutral seam token; the legend is real DOM.
const meta = {
  title: "View/DependencyGraph",
  component: DependencyGraph,
  decorators: [(Story) => <div className="p-4">{Story()}</div>],
} satisfies Meta<typeof DependencyGraph>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Linear: Story = { args: LINEAR_VM };
export const FanOut: Story = { args: FAN_OUT_VM };
export const Diamond: Story = { args: DIAMOND_VM };
export const MultiRoot: Story = { args: MULTI_ROOT_VM };
export const Disconnected: Story = { args: DISCONNECTED_VM };

// The 90° mobile rotation — a layout PARAMETER (the breakpoint wiring is change-4).
export const RotatedMobile: Story = { args: ROTATED_VM };

// The status-border legend's living record — one node per `DomainStatus`.
export const StatusBorders: Story = { args: STATUS_SPREAD_VM };

export const Empty: Story = { args: EMPTY_VM };
