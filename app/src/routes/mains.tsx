// The route MAINS — the canonical node content. Hub/Inbox/Project stay layout-neutral
// placeholders (Phase-5 fills them). 4b lights TWO minimally:
//
//   • `GoalMain`    — the §17.2 dependency graph, wired to the breakpoint→orientation
//     seam (`useViewport` → horizontal/vertical) and the jump→`onSelectBead` seam (a
//     node tap → router-navigate to the bead's canonical route). Still not a Phase-5
//     screen — just the DAG, wired.
//   • `SessionMain` — the live `TerminalStream` + `Composer` for the bead's run, so the
//     ComposerState machine is asserted end-to-end on a real surface (the R10 lane).
//
// Route content is layout-neutral: the LayoutShell decides region placement, so the same
// main renders inside whichever shell mounts.

import { useCallback } from "react";
import { useNavigate, useParams } from "@tanstack/react-router";

import type { BeadId, PromptAnswer, RunId } from "@orc/protocol";
import { Composer, DependencyGraph, PlaceholderMain, TerminalStream, Text } from "../view";
import type { GatewaySnapshot } from "../gateway";
import {
  useAgentStream,
  useCommand,
  useComposerState,
  useDependencyGraph,
  useProjection,
  useTopic,
  useViewport,
} from "../hooks";
import { navTargetFor, ROUTE_PATHS } from "./locations";

const SYSTEM_PROJECT = "proj-system";

export function HubMain() {
  return (
    <PlaceholderMain
      title="Hub"
      detail="The workspace overview — fleet vitals, live agents, and what needs you."
      testid="main-hub"
    />
  );
}

export function InboxMain() {
  return (
    <PlaceholderMain
      title="Inbox"
      detail="Decisions that need you — gates, questions, and review prompts."
      testid="main-inbox"
    />
  );
}

export function ProjectMain() {
  const { projectId } = useParams({ from: ROUTE_PATHS.project });
  return (
    <PlaceholderMain
      title="Project"
      id={projectId}
      detail="The project's goals, posture, and cost."
      testid="main-project"
    />
  );
}

/**
 * The Goal surface — the dependency graph, wired to the two deferred seams: the viewport
 * drives the DAG `orientation` (the 3c rotation capability — desktop horizontal / mobile
 * vertical), and a node tap navigates to that bead's canonical route (the 4a breadcrumb
 * model — jump rewrites to canonical, re-deriving the breadcrumb).
 */
export function GoalMain() {
  const { projectId, goalId } = useParams({ from: ROUTE_PATHS.goal });
  const viewport = useViewport();
  const navigate = useNavigate();
  const orientation = viewport === "mobile" ? "vertical" : "horizontal";

  const onSelect = useCallback(
    (beadId: BeadId) =>
      navigate(navTargetFor({ node: "Bead", projectId, goalId, beadId })),
    [navigate, projectId, goalId],
  );

  const { graph, onSelectBead } = useDependencyGraph(goalId, { orientation, onSelect });

  return (
    <section data-testid="main-goal" className="flex h-full min-h-0 flex-col gap-3">
      <Text variant="screenTitle" as="h1">
        Goal · {goalId}
      </Text>
      <DependencyGraph {...graph} onSelectBead={onSelectBead} className="min-h-0 flex-1" />
    </section>
  );
}

/** The first known run (the launched fleet run) — the minimal Session keying for 4b. */
const selectFirstRun = (s: GatewaySnapshot): RunId | null =>
  (Object.keys(s.runs)[0] as RunId | undefined) ?? null;

/**
 * The Session surface — minimally lights the live transcript + Composer for the bead's
 * run (4b keys off the first known run; the bead↔run roster join is Phase-5 + BF-2).
 * The primitives already exist; this is the real surface the R10 lane asserts the
 * ComposerState machine on, not a Phase-5 screen.
 */
export function SessionMain() {
  const { beadId } = useParams({ from: ROUTE_PATHS.bead });
  const run = useProjection(selectFirstRun);

  return (
    <section data-testid="main-session" className="flex h-full min-h-0 flex-col gap-3">
      <Text variant="screenTitle" as="h1">
        Session · {beadId}
      </Text>
      {run === null ? (
        <Text variant="meta" treatment="ink-tertiary" data-testid="session-waiting">
          Waiting for a live run…
        </Text>
      ) : (
        <LiveSession run={run} />
      )}
    </section>
  );
}

/** Subscribe the run's AgentStream and render its live transcript + Composer keystone. */
function LiveSession({ run }: { run: RunId }) {
  useTopic(SYSTEM_PROJECT, { topic: "AgentStream", run });
  const stream = useAgentStream(run);
  const composer = useComposerState(run);
  const { send } = useCommand();

  const onSend = useCallback(
    (text: string) => send({ family: "AgentControl", command: "SendPrompt", run, text }),
    [send, run],
  );
  const onHalt = useCallback(
    () => send({ family: "AgentControl", command: "Halt", run }),
    [send, run],
  );
  const onAnswer = useCallback(
    (answer: PromptAnswer) => send({ family: "AgentControl", command: "AnswerPrompt", run, answer }),
    [send, run],
  );

  return (
    <>
      <TerminalStream
        lines={stream.lines}
        cursor={stream.cursor}
        reconnected={stream.reconnected}
        topFade
        variant="session"
        className="min-h-0 flex-1"
      />
      <Composer state={composer} onSend={onSend} onQueue={onSend} onHalt={onHalt} onAnswer={onAnswer} />
    </>
  );
}
