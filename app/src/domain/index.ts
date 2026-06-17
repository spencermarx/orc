// Layer: domain — the headless, pure-TS core.
//
// BOUNDARY (dependency-cruiser-enforced): `domain/**` MUST NOT import `react`,
// `@tanstack/*`, or `gateway/**`. It imports the `@orc/protocol` wire *types*
// directly (no parallel DTO hierarchy) and is plain TypeScript — total functions
// over the closed wire enums, each exhaustive so a new wire variant is a compile
// error here. Testable with zero I/O and zero framework coupling.

// The generated `@theme` role vocabulary (drift-gated) the `Treatment` type rides.
export type { ColorRole } from "./color-roles.generated";
export { COLOR_ROLES } from "./color-roles.generated";

// Status → treatment maps (role-token identifiers, never raw classes).
export type {
  Treatment,
  StatusChip,
  InboxSeverity,
  CostLabel,
  CommandOutcomeTreatment,
} from "./treatments";
export {
  runStateToTreatment,
  statusToChip,
  inboxSeverity,
  inboxSeverityTreatment,
  needsYouCount,
  costFigureLabel,
  commandOutcomeTreatment,
  ALL_TREATMENTS,
} from "./treatments";

// ComposerState union + derivation (the SendPrompt-vs-AnswerPrompt split).
export type { ComposerState, AnswerOption, Halt } from "./composer";
export { composerStateFor } from "./composer";

// DockSource + roster/reach derivations.
export type { DockSource, ConversationalRole, BeadMergeState, MergeStateTag } from "./dock";
export {
  dockSourceFor,
  inhabitantOf,
  entityRefEq,
  isConversationalRole,
  reachTarget,
  beadMergeState,
  mergeStateTag,
} from "./dock";

// Pure selectors over the seeded query-results map (roster/beads/inbox/cost slices).
export type { QueryResults } from "./queries";
export { rosterFrom, beadsFrom, dependenciesFrom, inboxFrom, beadForRun, costFigureFor } from "./queries";

// Compact relative-age formatter (the bead-card footer).
export { formatAge } from "./age";

// War-Log row label/treatment map (the OrchestratorSurface dock rows).
export type { WarLogRowLabel } from "./war-log-row";
export { warLogRowLabel } from "./war-log-row";

// Lifecycle-rail node-state.
export type { RailNode, RailNodeState } from "./rail";
export { railNodeStates } from "./rail";

// Idempotency-key rule.
export { newIdempotencyKey, isIdempotencyKey } from "./idempotency";

// Branded chrome label + the relabelable-noun union (the relabel MAP is the gateway's).
export type { ChromeLabel, ChromeTerm } from "./chrome";
export { chromeLabel } from "./chrome";

// The canonical node hierarchy + the breadcrumb canonical-path model (the route tree
// mirrors it; the breadcrumb = canonical ancestor path of the current node).
export type { NodeLocation, NodeKind, Crumb } from "./navigation";
export {
  canonicalChain,
  canonicalCrumbs,
  entityRefForLocation,
  projectIdForLocation,
} from "./navigation";
