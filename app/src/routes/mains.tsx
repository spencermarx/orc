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

import { useCallback, useMemo } from "react";
import { useNavigate, useParams } from "@tanstack/react-router";

import type { BeadId, Condition, EntityRef, GoalView, ProjectView, PromptAnswer, RunId } from "@orc/protocol";
import { costRollupLabel } from "../domain";
import {
  Button,
  Composer,
  CostRollupPill,
  type CostRollupVM,
  DependencyGraph,
  GoalCard,
  GoalHistoryTable,
  type GoalHistoryRowVM,
  PlaceholderMain,
  RepoPathSubline,
  StatusChip,
  TerminalStream,
  Text,
} from "../view";
import type { GatewaySnapshot } from "../gateway";
import {
  useAgentStream,
  useCommand,
  useComposerState,
  useCost,
  useDependencyGraph,
  useGoalCard,
  useGoalHistory,
  useGoals,
  useProject,
  useProjection,
  useTopic,
  useViewport,
} from "../hooks";
import { navTargetFor, ROUTE_PATHS } from "./locations";

const SYSTEM_PROJECT = "proj-system";

// HubMain stays a placeholder ON PURPOSE: the Hub's cross-project metrics are a
// server-owned rollup (§28 forbids the client deriving "stalled" by fanning out N
// per-project subscriptions and summing `RunState::Stalled`). It is blocked on the
// backend predecessor BF-8 / `add-workspace-rollup` → `add-hub-surface`; do NOT fake the
// rollup here.
export function HubMain() {
  return (
    <PlaceholderMain
      title="Hub"
      detail="The workspace overview — fleet vitals, live agents, and what needs you."
      testid="main-hub"
    />
  );
}

// InboxMain stays a placeholder until Phase-5 change (3) `add-inbox-surface` (Inbox +
// History, the §12 mobile centerpiece, BF-6 live auto-clear) — its data is the deployed
// `Inbox{project}` query; this is sequencing, not a wire gap.
export function InboxMain() {
  return (
    <PlaceholderMain
      title="Inbox"
      detail="Decisions that need you — gates, questions, and review prompts."
      testid="main-inbox"
    />
  );
}

/**
 * The Project (§13) monitoring surface — one hook view-model (`useGoals`'s discriminated
 * `ProjectSurfaceState`) fed into two presentational shells (desktop / mobile via
 * `useViewport`), with all five acceptance states (loading / disconnected / degraded /
 * empty / ready) owned HERE (SF-2). The right-edge OrchestratorSurface dock is the
 * shell's (reused as-is, non-empty thanks to the BF-3 cold seed the `(project, Fleet)`
 * subscription triggers). No fifth `features/` layer: this route main composes the
 * `useGoals`/`useProject`/`useGoalHistory`/`useCost` hooks + the props-only molecules,
 * rendering a `<GoalCardContainer>` per goal (each reads only its own slots — SF-1).
 */
export function ProjectMain() {
  const { projectId } = useParams({ from: ROUTE_PATHS.project });
  const viewport = useViewport();
  const surface = useGoals(projectId);
  const project = useProject(projectId);
  const costScope = useMemo<EntityRef>(() => ({ entity: "Project", id: projectId }), [projectId]);
  const cost = costRollupLabel(useCost(costScope) ?? COST_UNAVAILABLE);
  const history = useGoalHistory(projectId);

  // The `+New-goal` affordance renders here; its creation modal lands in change (4).
  const onNewGoal = useCallback(() => {
    // Intentionally inert until `add-goal-creation-flow` wires the modal target.
  }, []);

  // Terminal acceptance states — no header to anchor (the data is unreachable).
  if (surface.kind === "disconnected") {
    return <SurfaceMessage testid="project-disconnected" text="Project unavailable — daemon disconnected" />;
  }
  if (surface.kind === "loading") {
    return (
      <SurfaceMessage
        testid="project-loading"
        text={surface.reconnecting ? "Reconnecting…" : "Loading project…"}
      />
    );
  }

  // empty | ready — the composed surface (header + bento +, on desktop, the history table).
  const cardCost: CostRollupVM = { label: cost.label, treatment: cost.treatment };
  const goals = surface.kind === "ready" ? surface.goals : EMPTY_GOAL_LIST;
  const conditions = surface.kind === "ready" ? surface.conditions : EMPTY_CONDITIONS;
  const shell = { project, cost: cardCost, goals, conditions, reconnecting: surface.reconnecting, onNewGoal };
  return viewport === "mobile" ? (
    <MobileProjectSurface {...shell} />
  ) : (
    <DesktopProjectSurface {...shell} history={history} />
  );
}

const COST_UNAVAILABLE = { availability: "Unavailable" } as const;
const EMPTY_GOAL_LIST: readonly GoalView[] = [];
const EMPTY_CONDITIONS: readonly Condition[] = [];

/** A centered single-line surface state (loading / disconnected) — the §29 honest fallback. */
function SurfaceMessage({ testid, text }: { testid: string; text: string }) {
  return (
    <section
      data-testid="main-project"
      className="flex h-full min-h-0 flex-col items-center justify-center gap-3"
    >
      <Text variant="meta" treatment="ink-tertiary" data-testid={testid}>
        {text}
      </Text>
    </section>
  );
}

type ProjectShellProps = {
  project: ProjectView | null;
  cost: CostRollupVM;
  goals: readonly GoalView[];
  conditions: readonly Condition[];
  reconnecting: boolean;
  onNewGoal: () => void;
};

/**
 * The shared header — name + mono repo subline + posture pill + cost pill + new-goal.
 * INVARIANT (S2-9): this header is **null-safe** by construction — it renders a "Project"
 * placeholder name and omits the posture/path when `project === null` (the `Projects` slot
 * may lag the `Goals` slot). So it is safe to render in any non-terminal surface state; do
 * NOT add a `project!` non-null assumption here, and any future move outside the loading
 * guard stays correct.
 */
function ProjectHeader({ project, cost, onNewGoal }: { project: ProjectView | null; cost: CostRollupVM; onNewGoal: () => void }) {
  return (
    <header className="flex flex-wrap items-center gap-3">
      <Text variant="screenTitle" as="h1" truncate className="min-w-0">
        {project?.name ?? "Project"}
      </Text>
      {project?.repo_path != null && <RepoPathSubline path={project.repo_path} />}
      {project !== null && <StatusChip label={project.autonomy} tone="neutral" />}
      <CostRollupPill label={cost.label} treatment={cost.treatment} label_a11y="Project cost" />
      {/* The `+New-goal` affordance renders; its modal lands in change (4) — inert until then. */}
      <div className="ml-auto" data-testid="new-goal-inert">
        <Button tone="primary" onPress={onNewGoal}>
          New goal
        </Button>
      </div>
    </header>
  );
}

/** The degraded marker — data may be stale while the socket reconnects (SF-2). */
function ReconnectingMarker() {
  return (
    <Text variant="meta" treatment="cond-fyi" data-testid="project-degraded">
      Reconnecting — data may be stale…
    </Text>
  );
}

/** The empty bento — honest "No active goals" (the surface's empty acceptance state). */
function EmptyGoals() {
  return (
    <div
      data-testid="goals-empty"
      className="flex items-center justify-center rounded-panel border border-dashed border-seam p-8"
    >
      <Text variant="meta" treatment="ink-tertiary">
        No active goals
      </Text>
    </div>
  );
}

/** A single goal's card — its own container so it re-derives only on its own slot changes (SF-1). */
function GoalCardContainer({ goal, conditions }: { goal: GoalView; conditions: readonly Condition[] }) {
  const vm = useGoalCard(goal, conditions);
  return <GoalCard {...vm} />;
}

function GoalsBento({
  goals,
  conditions,
  columns,
}: {
  goals: readonly GoalView[];
  conditions: readonly Condition[];
  columns: 1 | 2;
}) {
  if (goals.length === 0) return <EmptyGoals />;
  return (
    <div className={columns === 2 ? "grid grid-cols-2 gap-3" : "flex flex-col gap-3"}>
      {goals.map((goal) => (
        <GoalCardContainer key={goal.id} goal={goal} conditions={conditions} />
      ))}
    </div>
  );
}

/** Desktop: two-column bento + the Goal-History table below it. */
function DesktopProjectSurface({
  project,
  cost,
  goals,
  conditions,
  reconnecting,
  history,
  onNewGoal,
}: ProjectShellProps & { history: readonly GoalHistoryRowVM[] }) {
  return (
    <section data-testid="main-project" className="flex h-full min-h-0 flex-col gap-4 overflow-auto">
      {reconnecting && <ReconnectingMarker />}
      <ProjectHeader project={project} cost={cost} onNewGoal={onNewGoal} />
      <GoalsBento goals={goals} conditions={conditions} columns={2} />
      <div className="flex flex-col gap-2">
        <Text variant="eyebrow" as="h2">
          Goal history
        </Text>
        <GoalHistoryTable rows={history} />
      </div>
    </section>
  );
}

/** Mobile: stacked single-column goals only — the history table is omitted (§29.9). */
function MobileProjectSurface({ project, cost, goals, conditions, reconnecting, onNewGoal }: ProjectShellProps) {
  return (
    <section data-testid="main-project" className="flex h-full min-h-0 flex-col gap-4 overflow-auto">
      {reconnecting && <ReconnectingMarker />}
      <ProjectHeader project={project} cost={cost} onNewGoal={onNewGoal} />
      <GoalsBento goals={goals} conditions={conditions} columns={1} />
    </section>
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
