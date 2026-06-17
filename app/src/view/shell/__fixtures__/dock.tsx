// Storybook/RTL fixtures (NOT shipped) — representative `DockVM`s for the Dock VR
// stories and the chrome fixture. Under `__fixtures__` so it is excluded from
// tsc/eslint/dep-cruiser, and MAY call domain *values* (`composerStateFor`,
// `inboxSeverity*`) to build realistic, deterministic view-models.

import { composerStateFor, inboxSeverity, inboxSeverityTreatment } from "../../../domain";
import type { ComposerState } from "../../../domain";
import type { ComposerCallbacks } from "../../components/Composer";
import { STREAMING_LINES } from "../../components/__fixtures__/stream-fixtures";
import type { DockVM } from "../Dock";

const noop = () => {};
const CALLBACKS: ComposerCallbacks = {
  onSend: noop,
  onQueue: noop,
  onHalt: noop,
  onAnswer: noop,
  onRelaunch: noop,
};

function agentRun(composer: ComposerState, reconnected = false): DockVM {
  return {
    reach: null,
    disabled: false,
    body: {
      kind: "AgentRun",
      runLabel: "Engineer · run-7af",
      lines: STREAMING_LINES,
      cursor: true,
      reconnected,
      composer,
      callbacks: CALLBACKS,
    },
  };
}

export const AGENT_RUN_LIVE = agentRun(composerStateFor("Working", null, "Engineer", true));
export const AGENT_RUN_IDLE = agentRun(composerStateFor("Idle", null, "Engineer", true));
export const AGENT_RUN_AWAITING = agentRun(composerStateFor("Awaiting", "Permission", "Engineer", true));
export const AGENT_RUN_STALLED = agentRun(composerStateFor("Stalled", null, "Engineer", true));
export const AGENT_RUN_DEAD = agentRun(composerStateFor("Dead", null, "Engineer", true));

const inboxRow = (id: string, kind: "Question" | "PlanReview" | "BudgetAlert", title: string) => {
  const severity = inboxSeverity(kind, null);
  return { id, kind, title, severity, treatment: inboxSeverityTreatment(severity) };
};

export const ORCHESTRATOR: DockVM = {
  reach: null,
  disabled: false,
  body: {
    kind: "OrchestratorSurface",
    warLog: [
      { id: "12", label: "Engineer spawned", treatment: "state-working" },
      { id: "13", label: "Bead lexer created", treatment: "status-pending" },
      { id: "14", label: "Review · Approved (R1)", treatment: "status-reviewing" },
    ],
    inbox: [
      inboxRow("c1", "Question", "Which parser strategy for the lexer?"),
      inboxRow("c2", "PlanReview", "Plan ready for the parser goal"),
    ],
    needsYou: 2,
  },
};

/** BF-3: a cold OrchestratorSurface — the honest "no recent activity yet" empty. */
export const ORCHESTRATOR_EMPTY: DockVM = {
  reach: null,
  disabled: false,
  body: { kind: "OrchestratorSurface", warLog: [], inbox: [], needsYou: 0 },
};

/** A Reach header — talking to a reached node, with a one-tap back to the native node. */
export const REACH: DockVM = {
  ...AGENT_RUN_LIVE,
  reach: { targetLabel: "Bead lexer", nativeLabel: "Goal parser", onBack: noop },
};

export const DISABLED: DockVM = { ...AGENT_RUN_LIVE, disabled: true };
