// The `ComposerState` discriminated union + its derivation. Total and
// `never`-defaulted on **both** `RunState` and `AwaitingKind`, so a new liveness
// state or await modality is a compile error here. The send command is split by
// modality: Working/Idle/Question → free-text `SendPrompt`; Permission/Menu →
// typed `AnswerPrompt` (never a free-text box into a menu); `Unknown`/null await →
// `AwaitingText` (the safe superset — never synthesize a menu). Hub/Project (no
// inhabiting run) → `OrchestratorDirective` (affordances only, no free-text send).

import type { AgentRole, AwaitingKind, RunState } from "@orc/protocol";

/** The Live→Stopped edge — present on `WorkerLive`/`Stalled` only. */
export type Halt = { control: "Halt" };
const HALT: Halt = { control: "Halt" };

/** A typed answer affordance for a Permission/Menu await (the `AnswerPrompt` modality). */
export type AnswerOption = { answer: "Approve" } | { answer: "Deny" } | { answer: "Choice" };

export type ComposerState =
  // Hub/Project — no agent, no free-text send; orchestration affordances only.
  | { state: "OrchestratorDirective" }
  // Working — queue a follow-up while live, or Halt.
  | { state: "WorkerLive"; queue: true; halt: Halt }
  // Idle — free-text `SendPrompt`.
  | { state: "WorkerIdle"; send: "SendPrompt" }
  // Question/Unknown await — free-text `SendPrompt`.
  | { state: "AwaitingText"; send: "SendPrompt" }
  // Permission/Menu await — typed `AnswerPrompt`, never free text.
  | { state: "AwaitingChoice"; answers: readonly AnswerOption[] }
  // Stalled — auto-respawning; Halt remains available.
  | { state: "Stalled"; respawning: true; halt: Halt }
  // Dead — terminal; relaunch.
  | { state: "Dead"; relaunch: true };

/** The orchestrator roles that are never launched as a conversational run. */
function isOrchestratorRole(role: AgentRole): boolean {
  return role === "RootOrc" || role === "ProjectOrc";
}

/**
 * Derive the composer for a dock target. `runPresent` is whether an inhabiting run
 * exists (Hub/Project have none); `awaitingKind` is the per-run fold the gateway
 * hydrates (null = a gap before the kind lands → the `AwaitingText` safe default).
 */
export function composerStateFor(
  runState: RunState,
  awaitingKind: AwaitingKind | null,
  role: AgentRole,
  runPresent: boolean,
): ComposerState {
  // No inhabiting run, or a defensively-excluded orchestrator role → no transcript.
  if (!runPresent || isOrchestratorRole(role)) {
    return { state: "OrchestratorDirective" };
  }
  switch (runState) {
    case "Working":
      return { state: "WorkerLive", queue: true, halt: HALT };
    case "Idle":
      return { state: "WorkerIdle", send: "SendPrompt" };
    case "Awaiting":
      return awaitingComposer(awaitingKind);
    case "Stalled":
      return { state: "Stalled", respawning: true, halt: HALT };
    case "Dead":
      return { state: "Dead", relaunch: true };
    default: {
      const _never: never = runState;
      return _never;
    }
  }
}

/** The await sub-derivation — `never`-defaulted on `AwaitingKind`; null → `AwaitingText`. */
function awaitingComposer(kind: AwaitingKind | null): ComposerState {
  if (kind === null) return { state: "AwaitingText", send: "SendPrompt" };
  switch (kind) {
    case "Permission":
      return { state: "AwaitingChoice", answers: [{ answer: "Approve" }, { answer: "Deny" }] };
    case "Menu":
      return { state: "AwaitingChoice", answers: [{ answer: "Choice" }] };
    case "Question":
      return { state: "AwaitingText", send: "SendPrompt" };
    case "Unknown":
      return { state: "AwaitingText", send: "SendPrompt" };
    default: {
      const _never: never = kind;
      return _never;
    }
  }
}
