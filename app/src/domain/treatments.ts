// Status → treatment maps: total functions over the closed wire enums, each
// exhaustive so **adding a wire enum variant is a compile error here** (the
// frontend analogue of the backend's exhaustive `match`). A `Treatment` is a
// role-token identifier (a `ColorRole` generated from `styles.css` `@theme`) —
// never a raw Tailwind class, never the lossy 4-tone chip key. The View layer
// (change 3) resolves a role → utility classes and may bucket to a chip tone;
// the `domain ⊀ view` boundary holds because the shared vocabulary is `@theme`.

import type {
  CommandOutcome,
  ConditionCause,
  ConditionKind,
  CostFigure,
  DomainStatus,
  Harness,
  InboxEntry,
  RunState,
  WireError,
} from "@orc/protocol";

import type { ColorRole } from "./color-roles.generated";

/** A Domain treatment is exactly a generated `@theme` role token (drift-gated). */
export type Treatment = ColorRole;

// ── RunState → liveness treatment (bare string-union → `satisfies Record`). ───
// Stalled ≠ Dead ≠ Idle: the precise role survives (not collapsed to one "danger").
export const runStateToTreatment = (run: RunState): Treatment => RUN_STATE_TREATMENT[run];

const RUN_STATE_TREATMENT = {
  Idle: "state-idle",
  Working: "state-working",
  Awaiting: "state-awaiting",
  Stalled: "state-stalled",
  Dead: "state-dead",
} as const satisfies Record<RunState, Treatment>;

// ── DomainStatus → chip (round-bearing). Discriminated union → exhaustive
// `switch` + `never` default; `Reviewing{round}` renders "REVIEWING · R2". ─────
export type StatusChip = { label: string; treatment: Treatment };

export function statusToChip(status: DomainStatus): StatusChip {
  // Labels are display-cased (title case, not UPPERCASE): a status chip is read by
  // color first; mixed case keeps its x-height below a title's so the badge stays
  // subordinate to the title beside it (uppercase caps-height = font-size, which
  // makes a tiny badge read as tall as a larger mixed-case title).
  switch (status.status) {
    case "Building":
      return { label: "Building", treatment: "status-building" };
    case "Reviewing":
      return { label: `Reviewing · R${status.round}`, treatment: "status-reviewing" };
    case "Question":
      return { label: "Question", treatment: "status-question" };
    case "Blocked":
      return { label: "Blocked", treatment: "status-blocked" };
    case "Resolving":
      return { label: "Resolving", treatment: "status-resolving" };
    case "Pending":
      return { label: "Pending", treatment: "status-pending" };
    case "Paused":
      return { label: "Paused", treatment: "status-paused" };
    case "Done":
      return { label: "Done", treatment: "status-done" };
    default: {
      const _never: never = status;
      return _never;
    }
  }
}

// ── Inbox severity. Total over the 10 `ConditionKind`; the `Escalation` arm
// branches on `cause` (a budget escalation is FYI, others are needs-you). It is
// the presentation enrichment and SHALL agree with `InboxEntry.needs_you`. ─────
export type InboxSeverity = "NeedsYou" | "Fyi" | "Ack";

const INBOX_SEVERITY = {
  PlanReview: () => "NeedsYou",
  Question: () => "NeedsYou",
  Blocked: () => "NeedsYou",
  GoalReview: () => "NeedsYou",
  Delivery: () => "NeedsYou",
  // The load-bearing branch: a budget-capped escalation is informational (the
  // circuit-breaker already paused dispatch); every other escalation needs you.
  Escalation: (cause: ConditionCause | null) => (cause === "Budget" ? "Fyi" : "NeedsYou"),
  PlanInvalidated: () => "Fyi",
  Capacity: () => "Fyi",
  BudgetAlert: () => "Fyi",
  GoalComplete: () => "Ack",
} as const satisfies Record<ConditionKind, (cause: ConditionCause | null) => InboxSeverity>;

export function inboxSeverity(kind: ConditionKind, cause: ConditionCause | null): InboxSeverity {
  return INBOX_SEVERITY[kind](cause);
}

export const inboxSeverityTreatment = (severity: InboxSeverity): Treatment =>
  INBOX_SEVERITY_TREATMENT[severity];

const INBOX_SEVERITY_TREATMENT = {
  NeedsYou: "cond-needs-you",
  Fyi: "cond-fyi",
  Ack: "cond-ack",
} as const satisfies Record<InboxSeverity, Treatment>;

/** The "Needs you" rollup — items whose presentation severity demands attention. */
export function needsYouCount(entries: readonly InboxEntry[]): number {
  return entries.filter(
    (e) => inboxSeverity(e.condition.kind, e.condition.cause) === "NeedsYou",
  ).length;
}

// ── Cost honesty. Discriminated on `availability` → exhaustive `switch`; the
// `Unavailable` arm names the harness ("no telemetry · ‹harness›"), never $0. ──
export type CostLabel = { label: string; treatment: Treatment };

export function costFigureLabel(figure: CostFigure, harness: Harness): CostLabel {
  switch (figure.availability) {
    case "Known":
      return { label: `$${figure.cost_usd.toFixed(2)}`, treatment: "cost-known" };
    case "Estimated":
      return { label: `~$${figure.cost_usd.toFixed(2)}`, treatment: "cost-estimated" };
    case "Unavailable":
      return { label: `no telemetry · ${harness}`, treatment: "cost-unavailable" };
    default: {
      const _never: never = figure;
      return _never;
    }
  }
}

// ── Cost rollup pill (§13/§27). The harness-less project/goal spend rollup: a
// neutral mono "$12 · 640k tok", or muted "cost unavailable" — never a green figure,
// never a fabricated $0. (Distinct from `costFigureLabel`, which names the harness in
// the per-run no-telemetry case; a rolled-up scope spans harnesses, so it does not.) ─
export function costRollupLabel(figure: CostFigure): CostLabel {
  switch (figure.availability) {
    case "Known":
      return { label: `$${figure.cost_usd.toFixed(2)} · ${formatTokens(figure.tokens)}`, treatment: "cost-known" };
    case "Estimated":
      return { label: `~$${figure.cost_usd.toFixed(2)} · ${formatTokens(figure.tokens)}`, treatment: "cost-estimated" };
    case "Unavailable":
      return { label: "cost unavailable", treatment: "cost-unavailable" };
    default: {
      const _never: never = figure;
      return _never;
    }
  }
}

/** Compact token count — `640k tok` / `1.2M tok` / `820 tok`. */
function formatTokens(tokens: bigint): string {
  const n = Number(tokens);
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M tok`;
  if (n >= 1_000) return `${Math.round(n / 1_000)}k tok`;
  return `${n} tok`;
}

// ── Command outcome. Discriminated on `outcome` → exhaustive `switch`. Applied/
// Duplicate are silent (read-your-writes already succeeded); Rejected surfaces an
// inline error carrying its reason. ──────────────────────────────────────────
export type CommandOutcomeTreatment =
  | { kind: "Silent" }
  | { kind: "Error"; reason: string; treatment: Treatment };

export function commandOutcomeTreatment(outcome: CommandOutcome): CommandOutcomeTreatment {
  switch (outcome.outcome) {
    case "Applied":
    case "Duplicate":
      return { kind: "Silent" };
    case "Rejected":
      return { kind: "Error", reason: outcome.reason, treatment: "status-blocked" };
    default: {
      const _never: never = outcome;
      return _never;
    }
  }
}

// ── Protocol error (N-1). A `WireError` is a global protocol-level signal
// (`Unauthorized`/`UnknownTopic`/`BadRequest`), surfaced as an R9 toast — exhaustive
// `switch` + `never` default, so a new wire-error variant is a compile error here. ──
export function wireErrorLabel(error: WireError): string {
  switch (error.error) {
    case "Unauthorized":
      return "Unauthorized — the daemon rejected this client.";
    case "UnknownTopic":
      return "Unknown topic — a subscription was refused by the daemon.";
    case "BadRequest":
      return `Bad request — ${error.detail}`;
    default: {
      const _never: never = error;
      return _never;
    }
  }
}

/** Every treatment the maps can emit — the token-existence gate iterates this. */
export const ALL_TREATMENTS: readonly Treatment[] = [
  ...Object.values(RUN_STATE_TREATMENT),
  ...Object.values(INBOX_SEVERITY_TREATMENT),
  "status-building",
  "status-reviewing",
  "status-question",
  "status-blocked",
  "status-resolving",
  "status-pending",
  "status-paused",
  "status-done",
  "cost-known",
  "cost-estimated",
  "cost-unavailable",
];
