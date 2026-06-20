// Treatment→class resolution — lives in `view/` (never `domain/`): the Domain
// names a `Treatment` (a semantic `ColorRole`), the View turns it into utility
// classes. The shared vocabulary across the boundary is the `@theme` `--color-*`
// role tier, not a TS module, so `domain ⊀ view` holds.
//
// TWO resolvers, two fidelities:
//   • `roleClasses(role)` — the PRECISE path. Every `ColorRole` keeps its own
//     `text-/bg-/border-/dot` utilities (Stalled ≠ Dead ≠ Idle). The strings are
//     spelled out **literally** (a `satisfies Record<ColorRole, …>` total map)
//     because Tailwind v4's scanner only sees literal class names — a
//     `text-${role}` template would extract nothing.
//   • `treatmentToTone(treatment)` — the deliberately LOSSY path. The many roles
//     bucket many→4 onto `ChipTone` for the chip *fill only*. Its codomain has
//     **no green** member, so green-discipline holds even here: a status/needs-you
//     chip is structurally incapable of rendering green.

import type { ColorRole, Treatment } from "../domain";

import type { ChipTone } from "./variants";

/** The four utility slots a role resolves to (each a literal Tailwind class). */
export type RoleClasses = {
  /** Foreground text in the role color. */
  readonly text: string;
  /** Solid fill in the role color (halos, phase nodes, raised surfaces). */
  readonly bg: string;
  /** Hairline/border in the role color. */
  readonly border: string;
  /** A status nub/dot fill in the role color. */
  readonly dot: string;
};

// The full, precise role→utilities table — total over `ColorRole` (a new token is
// a compile error here). Literal strings so Tailwind extracts every utility.
const ROLE_CLASSES = {
  "attention-tint": { text: "text-attention-tint", bg: "bg-attention-tint", border: "border-attention-tint", dot: "bg-attention-tint" },
  "await-choice": { text: "text-await-choice", bg: "bg-await-choice", border: "border-await-choice", dot: "bg-await-choice" },
  "await-question": { text: "text-await-question", bg: "bg-await-question", border: "border-await-question", dot: "bg-await-question" },
  "await-unknown": { text: "text-await-unknown", bg: "bg-await-unknown", border: "border-await-unknown", dot: "bg-await-unknown" },
  "budget-alert": { text: "text-budget-alert", bg: "bg-budget-alert", border: "border-budget-alert", dot: "bg-budget-alert" },
  "budget-overcap": { text: "text-budget-overcap", bg: "bg-budget-overcap", border: "border-budget-overcap", dot: "bg-budget-overcap" },
  "budget-within": { text: "text-budget-within", bg: "bg-budget-within", border: "border-budget-within", dot: "bg-budget-within" },
  "cond-ack": { text: "text-cond-ack", bg: "bg-cond-ack", border: "border-cond-ack", dot: "bg-cond-ack" },
  "cond-fyi": { text: "text-cond-fyi", bg: "bg-cond-fyi", border: "border-cond-fyi", dot: "bg-cond-fyi" },
  "cond-needs-you": { text: "text-cond-needs-you", bg: "bg-cond-needs-you", border: "border-cond-needs-you", dot: "bg-cond-needs-you" },
  "cost-estimated": { text: "text-cost-estimated", bg: "bg-cost-estimated", border: "border-cost-estimated", dot: "bg-cost-estimated" },
  "cost-known": { text: "text-cost-known", bg: "bg-cost-known", border: "border-cost-known", dot: "bg-cost-known" },
  "cost-unavailable": { text: "text-cost-unavailable", bg: "bg-cost-unavailable", border: "border-cost-unavailable", dot: "bg-cost-unavailable" },
  "ink": { text: "text-ink", bg: "bg-ink", border: "border-ink", dot: "bg-ink" },
  "ink-quaternary": { text: "text-ink-quaternary", bg: "bg-ink-quaternary", border: "border-ink-quaternary", dot: "bg-ink-quaternary" },
  "ink-secondary": { text: "text-ink-secondary", bg: "bg-ink-secondary", border: "border-ink-secondary", dot: "bg-ink-secondary" },
  "ink-tertiary": { text: "text-ink-tertiary", bg: "bg-ink-tertiary", border: "border-ink-tertiary", dot: "bg-ink-tertiary" },
  "live": { text: "text-live", bg: "bg-live", border: "border-live", dot: "bg-live" },
  "phase-active": { text: "text-phase-active", bg: "bg-phase-active", border: "border-phase-active", dot: "bg-phase-active" },
  "primary-action": { text: "text-primary-action", bg: "bg-primary-action", border: "border-primary-action", dot: "bg-primary-action" },
  "ring-focus": { text: "text-ring-focus", bg: "bg-ring-focus", border: "border-ring-focus", dot: "bg-ring-focus" },
  "seam": { text: "text-seam", bg: "bg-seam", border: "border-seam", dot: "bg-seam" },
  "seam-reconnect": { text: "text-seam-reconnect", bg: "bg-seam-reconnect", border: "border-seam-reconnect", dot: "bg-seam-reconnect" },
  "seam-strong": { text: "text-seam-strong", bg: "bg-seam-strong", border: "border-seam-strong", dot: "bg-seam-strong" },
  "seam-strongest": { text: "text-seam-strongest", bg: "bg-seam-strongest", border: "border-seam-strongest", dot: "bg-seam-strongest" },
  "shell-degraded": { text: "text-shell-degraded", bg: "bg-shell-degraded", border: "border-shell-degraded", dot: "bg-shell-degraded" },
  "state-awaiting": { text: "text-state-awaiting", bg: "bg-state-awaiting", border: "border-state-awaiting", dot: "bg-state-awaiting" },
  "state-dead": { text: "text-state-dead", bg: "bg-state-dead", border: "border-state-dead", dot: "bg-state-dead" },
  "state-idle": { text: "text-state-idle", bg: "bg-state-idle", border: "border-state-idle", dot: "bg-state-idle" },
  "state-stalled": { text: "text-state-stalled", bg: "bg-state-stalled", border: "border-state-stalled", dot: "bg-state-stalled" },
  "state-working": { text: "text-state-working", bg: "bg-state-working", border: "border-state-working", dot: "bg-state-working" },
  "status-blocked": { text: "text-status-blocked", bg: "bg-status-blocked", border: "border-status-blocked", dot: "bg-status-blocked" },
  "status-building": { text: "text-status-building", bg: "bg-status-building", border: "border-status-building", dot: "bg-status-building" },
  "status-done": { text: "text-status-done", bg: "bg-status-done", border: "border-status-done", dot: "bg-status-done" },
  "status-paused": { text: "text-status-paused", bg: "bg-status-paused", border: "border-status-paused", dot: "bg-status-paused" },
  "status-pending": { text: "text-status-pending", bg: "bg-status-pending", border: "border-status-pending", dot: "bg-status-pending" },
  "status-question": { text: "text-status-question", bg: "bg-status-question", border: "border-status-question", dot: "bg-status-question" },
  "status-resolving": { text: "text-status-resolving", bg: "bg-status-resolving", border: "border-status-resolving", dot: "bg-status-resolving" },
  "status-reviewing": { text: "text-status-reviewing", bg: "bg-status-reviewing", border: "border-status-reviewing", dot: "bg-status-reviewing" },
  "stream-success": { text: "text-stream-success", bg: "bg-stream-success", border: "border-stream-success", dot: "bg-stream-success" },
  "surface-bg": { text: "text-surface-bg", bg: "bg-surface-bg", border: "border-surface-bg", dot: "bg-surface-bg" },
  "surface-canvas": { text: "text-surface-canvas", bg: "bg-surface-canvas", border: "border-surface-canvas", dot: "bg-surface-canvas" },
  "surface-control": { text: "text-surface-control", bg: "bg-surface-control", border: "border-surface-control", dot: "bg-surface-control" },
  "surface-panel": { text: "text-surface-panel", bg: "bg-surface-panel", border: "border-surface-panel", dot: "bg-surface-panel" },
  "surface-raised": { text: "text-surface-raised", bg: "bg-surface-raised", border: "border-surface-raised", dot: "bg-surface-raised" },
  "surface-terminal": { text: "text-surface-terminal", bg: "bg-surface-terminal", border: "border-surface-terminal", dot: "bg-surface-terminal" },
} as const satisfies Record<ColorRole, RoleClasses>;

/** Resolve a `ColorRole` to its precise utility slots (every role survives distinctly). */
export function roleClasses(role: ColorRole): RoleClasses {
  return ROLE_CLASSES[role];
}

// The lossy chip-fill bucketing — many roles → 4 tones. Total over `Treatment`
// (= `ColorRole`) so a new token must be classified here. The codomain (`ChipTone`)
// has no green: a status/needs-you chip is structurally un-green-able.
//   info      — blue: review / plan / resolve / in-flight active / typed choice.
//   attention — amber: question / needs-you / awaiting / budget / reconnect seam.
//   danger    — red: blocked / stalled / dead / degraded shell.
//   neutral   — gray: idle / pending / paused / done / cost / ink / surfaces / seams.
const TREATMENT_TONE = {
  "attention-tint": "attention",
  "await-choice": "info",
  "await-question": "attention",
  "await-unknown": "neutral",
  "budget-alert": "attention",
  "budget-overcap": "attention",
  // The within-cap green role-door lives only on the precise `roleClasses` path
  // (the Meter fill); the chip-fill codomain is green-free, so it buckets to a
  // harmless non-green tone purely to keep this map total over `ColorRole`.
  "budget-within": "neutral",
  "cond-ack": "neutral",
  "cond-fyi": "info",
  "cond-needs-you": "attention",
  "cost-estimated": "neutral",
  "cost-known": "neutral",
  "cost-unavailable": "neutral",
  "ink": "neutral",
  "ink-quaternary": "neutral",
  "ink-secondary": "neutral",
  "ink-tertiary": "neutral",
  // Green role-door tokens bucket to a non-green tone (the chip fill can't be
  // green; the live/positive signal is carried by `LiveNub`/dot, not the chip).
  "live": "info",
  "phase-active": "info",
  "primary-action": "info",
  "ring-focus": "info",
  "seam": "neutral",
  "seam-reconnect": "attention",
  "seam-strong": "neutral",
  "seam-strongest": "neutral",
  "shell-degraded": "danger",
  "state-awaiting": "attention",
  "state-dead": "danger",
  "state-idle": "neutral",
  "state-stalled": "danger",
  "state-working": "info",
  "status-blocked": "danger",
  "status-building": "info",
  "status-done": "neutral",
  "status-paused": "neutral",
  "status-pending": "neutral",
  "status-question": "attention",
  "status-resolving": "info",
  "status-reviewing": "info",
  "stream-success": "info",
  "surface-bg": "neutral",
  "surface-canvas": "neutral",
  "surface-control": "neutral",
  "surface-panel": "neutral",
  "surface-raised": "neutral",
  "surface-terminal": "neutral",
} as const satisfies Record<Treatment, ChipTone>;

/** Bucket a `Treatment` to a green-free chip `ChipTone` (the lossy fill path). */
export function treatmentToTone(treatment: Treatment): ChipTone {
  return TREATMENT_TONE[treatment];
}
