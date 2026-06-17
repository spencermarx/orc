// `useDock(project, native)` — the live Dock **view-model** hook. It owns the §9
// Native/Reach resolution (`active = reachTarget(native, shellStore.reachTarget)`),
// resolves the dock source (`useDockSource`), subscribes the active run's AgentStream,
// and composes the per-arm view-models the props-only `Dock` chrome renders:
//
//   • AgentRun           → the parsed transcript (`useAgentStream`) + the `Composer`
//                          state (`useComposerState`) + the action callbacks
//                          (`useCommand` → SendPrompt / AnswerPrompt / Halt).
//   • OrchestratorSurface → the War-Log rows (`useWarLog` → `warLogRowLabel`) + the
//                          Inbox rows (`useInbox`), **no composer** (R2).
//
// There is **no fifth layer**: this hook returns the VM; the shell root renders the
// `Dock`. Hooks are called unconditionally (a non-AgentRun arm reads an absent run →
// the hooks' own null guards yield the empty/orchestrator view-models). BF-3: a cold
// War-Log is honestly empty. BF-4: the transcript carries text faithfully.

import { useCallback, useMemo } from "react";

import type {
  CommandKind,
  EntityRef,
  IdempotencyKey,
  ProjectId,
  PromptAnswer,
  RunId,
  Topic,
} from "@orc/protocol";
import {
  inboxSeverity,
  inboxSeverityTreatment,
  reachTarget,
  warLogRowLabel,
} from "../domain";
import type { DockBodyVM, DockInboxRowVM, DockReachVM, DockVM, WarLogRowVM } from "../view";
import { useAgentStream } from "./use-agent-stream";
import { useCommand } from "./use-command";
import { useComposerState } from "./use-composer-state";
import { useDockSource } from "./use-dock-source";
import { useInbox } from "./use-inbox";
import { useShellState, useShellDispatch } from "./shell-store";
import { useTopic } from "./use-topic";
import { useWarLog } from "./use-war-log";
import type { ShellState } from "./shell-store";

/** No inhabiting run → the absent-run sentinel (the hooks' null guards do the rest). */
const NO_RUN = "" as RunId;
/** A stable fallback entity for the term-only roots (Workspace/Inbox) → OrchestratorSurface. */
const WORKSPACE_REF: EntityRef = { entity: "Workspace", id: "ws-system" };
/** Newest-first, bounded — the dock shows the recent War-Log tail, not the full ring. */
const WAR_LOG_VISIBLE = 30;

const selectReach = (s: ShellState): EntityRef | null => s.reachTarget;

/** A human label for an entity — the Reach header noun ("talking to ‹Bead lexer›"). */
function entityLabel(entity: EntityRef | null): string {
  return entity === null ? "Workspace" : `${entity.entity} ${entity.id}`;
}

export function useDock(project: ProjectId, native: EntityRef | null, disabled: boolean): DockVM {
  const reach = useShellState(selectReach);
  const dispatch = useShellDispatch();
  const active = reachTarget(native ?? WORKSPACE_REF, reach);

  const source = useDockSource(active);
  const run = source.source === "AgentRun" ? source.run : NO_RUN;

  // Subscribe the active run's AgentStream when AgentRun; otherwise re-ref Fleet (a
  // ref-counted no-op alongside the shell's own Fleet subscription) so this stays one
  // unconditional `useTopic` call with no junk subscription for the orchestrator arm.
  const dockTopic: Topic =
    source.source === "AgentRun" ? { topic: "AgentStream", run: source.run } : { topic: "Fleet" };
  useTopic(project, dockTopic);

  const stream = useAgentStream(run);
  const composer = useComposerState(run);
  const warLog = useWarLog();
  const inbox = useInbox();

  const { send } = useCommand();
  const callbacks = useMemo(() => {
    const fire = (kind: CommandKind): IdempotencyKey => send(kind);
    return {
      onSend: (text: string) => fire({ family: "AgentControl", command: "SendPrompt", run, text }),
      onQueue: (text: string) => fire({ family: "AgentControl", command: "SendPrompt", run, text }),
      onHalt: () => fire({ family: "AgentControl", command: "Halt", run }),
      onAnswer: (answer: PromptAnswer) =>
        fire({ family: "AgentControl", command: "AnswerPrompt", run, answer }),
      // Relaunch (Dead arm) needs the full launch knobs — a Phase-5 affordance; no-op here.
      onRelaunch: undefined,
    };
  }, [send, run]);

  const reachVM = useCallback(
    (): DockReachVM | null =>
      reach === null
        ? null
        : {
            targetLabel: entityLabel(reach),
            nativeLabel: entityLabel(native),
            onBack: () => dispatch({ type: "setReachTarget", target: null }),
          },
    [reach, native, dispatch],
  );

  return useMemo((): DockVM => {
    let body: DockBodyVM;
    if (source.source === "AgentRun") {
      body = {
        kind: "AgentRun",
        runLabel: `${source.role} · ${source.run}`,
        lines: stream.lines,
        cursor: stream.cursor,
        reconnected: stream.reconnected,
        composer,
        callbacks,
      };
    } else {
      const rows: WarLogRowVM[] = [...warLog.entries]
        .reverse()
        .slice(0, WAR_LOG_VISIBLE)
        .map((e) => ({ id: String(e.seq), ...warLogRowLabel(e.event) }));
      const inboxRows: DockInboxRowVM[] = inbox.items.map((e) => {
        const severity = inboxSeverity(e.condition.kind, e.condition.cause);
        return {
          id: e.condition.id,
          kind: e.condition.kind,
          title: e.condition.detail ?? e.condition.kind,
          severity,
          treatment: inboxSeverityTreatment(severity),
        };
      });
      body = { kind: "OrchestratorSurface", warLog: rows, inbox: inboxRows, needsYou: inbox.needsYou };
    }
    // `disabled` is the R9 degraded state — the shell root passes it when Disconnected.
    return { reach: reachVM(), disabled, body };
  }, [source, stream, composer, callbacks, warLog, inbox, reachVM, disabled]);
}
