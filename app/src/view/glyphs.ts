// The lead-glyph map for `InboxRow` — one Lucide icon per `ConditionKind`,
// exhaustive over the 10 wire kinds (`satisfies Record<ConditionKind, …>`, so a
// new kind is a compile error here). Icons are Lucide line icons, never a unicode
// glyph or emoji (anti-slop §"no-emoji"); the InboxRow pairs this glyph with the
// KIND label and the `inboxSeverity` color.

import {
  Ban,
  CircleCheckBig,
  ClipboardCheck,
  FileWarning,
  Flag,
  Gauge,
  HelpCircle,
  PackageCheck,
  TriangleAlert,
  Wallet,
  type LucideIcon,
} from "lucide-react";

import type { ConditionKind } from "@orc/protocol";

const CONDITION_GLYPH = {
  PlanReview: ClipboardCheck,
  Question: HelpCircle,
  Blocked: Ban,
  GoalReview: Flag,
  Delivery: PackageCheck,
  Escalation: TriangleAlert,
  PlanInvalidated: FileWarning,
  Capacity: Gauge,
  GoalComplete: CircleCheckBig,
  BudgetAlert: Wallet,
} as const satisfies Record<ConditionKind, LucideIcon>;

/** The Lucide glyph that leads an inbox row for a given `ConditionKind`. */
export function conditionGlyph(kind: ConditionKind): LucideIcon {
  return CONDITION_GLYPH[kind];
}
