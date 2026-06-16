// The route MAINS — placeholder/skeleton components per canonical node (Phase-5 fills
// them). Each reads its machine-truth id from the route params and renders the shared
// props-only `PlaceholderMain`. These are route content only: layout-neutral (the
// LayoutShell decides region placement), so the same main renders inside whichever
// shell mounts.

import { useParams } from "@tanstack/react-router";

import { PlaceholderMain } from "../view";
import { ROUTE_PATHS } from "./locations";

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

export function GoalMain() {
  const { goalId } = useParams({ from: ROUTE_PATHS.goal });
  return (
    <PlaceholderMain
      title="Goal"
      id={goalId}
      detail="The goal's plan, beads, roster, and dependency graph."
      testid="main-goal"
    />
  );
}

export function SessionMain() {
  const { beadId } = useParams({ from: ROUTE_PATHS.bead });
  return (
    <PlaceholderMain
      title="Session"
      id={beadId}
      detail="The bead's live agent session — transcript + Composer (live in change 4b)."
      testid="main-session"
    />
  );
}
