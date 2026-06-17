// `Dock` — the live Dock CONTAINER chrome (fills 4a's `DockSlot` region in both
// shells). **Props-only `view/`**: the `useDock` hook (composition root) resolves the
// `DockVM` and hands it down; this renders it. There is **no fifth `features/` layer**.
//
// One view-model, two presentations: desktop = the right-edge column; mobile = the §29
// conversation-bar strip. Two body arms: **AgentRun** → the live `TerminalStream` +
// the `Composer` (the keystone); **OrchestratorSurface** → the War-Log + Inbox +
// command affordances, with **no composer** (R2). The **Reach** header swaps to
// "talking to ‹node›" + a one-tap "← back to ‹native›".
//
// BF-3: a cold War-Log renders an honest **"no recent activity yet"** empty (never a
// fabricated seed). BF-4: the transcript renders text faithfully (SGR color pends the
// Phase-5 raw-PTY fix — this never hard-depends on it). When `disabled` (the R9
// degraded shell), the body is wrapped in a `<fieldset disabled>` so every control is
// inert but **visible** (never a silently-dead-but-interactive surface).

import { ArrowLeft, ScrollText, SquareTerminal } from "lucide-react";

import type { ConditionKind } from "@orc/protocol";

import { cn } from "../cn";
import type { ComposerState, InboxSeverity, Treatment } from "../../domain";
import { Button } from "../components/Button";
import { Composer, type ComposerCallbacks } from "../components/Composer";
import { Dot } from "../components/Dot";
import { Icon } from "../components/Icon";
import { InboxRow } from "../components/InboxRow";
import { Text } from "../components/Text";
import { TerminalStream, type StreamLine } from "../components/TerminalStream";

/** The Reach header VM — present iff the dock is reaching a non-native node (§9). */
export type DockReachVM = {
  /** "talking to ‹targetLabel›". */
  targetLabel: string;
  /** "← back to ‹nativeLabel›" (clears the reach target). */
  nativeLabel: string;
  onBack: () => void;
};

/** A War-Log row VM — the human verb + its color role (from `warLogRowLabel`). */
export type WarLogRowVM = { id: string; label: string; treatment: Treatment };

/** An Inbox row VM for the OrchestratorSurface dock (severity + glyph from the domain). */
export type DockInboxRowVM = {
  id: string;
  kind: ConditionKind;
  title: string;
  severity: InboxSeverity;
  treatment: Treatment;
};

/** The two dock body arms — one VM, exhaustively rendered (`never` default). */
export type DockBodyVM =
  | {
      kind: "AgentRun";
      /** A human label for the inhabiting run (the dock header eyebrow). */
      runLabel: string;
      /** Already-parsed transcript lines (BF-4: text faithful; SGR color optional). */
      lines: readonly StreamLine[];
      cursor: boolean;
      reconnected: boolean;
      composer: ComposerState;
      callbacks: ComposerCallbacks;
    }
  | {
      kind: "OrchestratorSurface";
      /** The folded War-Log rows — **empty** until Fleet deltas arrive (BF-3). */
      warLog: readonly WarLogRowVM[];
      inbox: readonly DockInboxRowVM[];
      /** The authoritative "Needs you" count. */
      needsYou: number;
    };

export type DockVM = {
  reach: DockReachVM | null;
  /** The R9 degraded state — the dock stays visible but every control is inert. */
  disabled: boolean;
  body: DockBodyVM;
};

export type DockProps = DockVM & {
  /** The mobile conversation-bar presentation is a short bottom strip, not a column. */
  variant?: "column" | "bar";
  className?: string;
};

/** The dock header — the Reach swap, or the arm's default eyebrow. */
function DockHeader({ reach, title }: { reach: DockReachVM | null; title: string }) {
  if (reach) {
    return (
      <div className="flex flex-col gap-1">
        <div className="flex items-center gap-2">
          <Icon icon={SquareTerminal} size={16} className="text-ink-tertiary" />
          <Text variant="eyebrow">talking to {reach.targetLabel}</Text>
        </div>
        <Button tone="quiet" onPress={reach.onBack} className="justify-start gap-1 px-1 text-ink-tertiary">
          <Icon icon={ArrowLeft} size={14} />
          <Text variant="meta">back to {reach.nativeLabel}</Text>
        </Button>
      </div>
    );
  }
  return (
    <div className="flex items-center gap-2">
      <Icon icon={SquareTerminal} size={16} className="text-ink-tertiary" />
      <Text variant="eyebrow">{title}</Text>
    </div>
  );
}

/** The War-Log list — honest empty until Fleet deltas arrive (BF-3, never faked). */
function WarLog({ rows }: { rows: readonly WarLogRowVM[] }) {
  return (
    <section aria-label="War log" className="flex min-h-0 flex-1 flex-col gap-1.5 overflow-auto">
      <Text variant="eyebrow" className="flex items-center gap-1.5">
        <Icon icon={ScrollText} size={13} className="text-ink-tertiary" />
        War log
      </Text>
      {rows.length === 0 ? (
        <Text variant="meta" treatment="ink-quaternary" data-testid="war-log-empty">
          No recent activity yet.
        </Text>
      ) : (
        <ul className="flex flex-col gap-1">
          {rows.map((row) => (
            <li key={row.id} className="flex items-center gap-2">
              <Dot treatment={row.treatment} />
              <Text variant="meta" treatment="ink-secondary" truncate>
                {row.label}
              </Text>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

/** The OrchestratorSurface inbox affordance — the "Needs you" rollup + the live rows. */
function DockInbox({ rows, needsYou }: { rows: readonly DockInboxRowVM[]; needsYou: number }) {
  return (
    <section aria-label="Inbox" className="flex shrink-0 flex-col gap-1.5 border-t border-seam pt-2">
      <Text variant="eyebrow">
        Inbox · {needsYou} needs you
      </Text>
      {rows.length === 0 ? (
        <Text variant="meta" treatment="ink-quaternary">
          Nothing needs you.
        </Text>
      ) : (
        <ul className="flex flex-col gap-0.5">
          {rows.map((row) => (
            <li key={row.id}>
              <InboxRow kind={row.kind} title={row.title} severity={row.severity} treatment={row.treatment} />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

/** The AgentRun body — the live transcript + the Composer keystone. */
function AgentRunBody({ body }: { body: Extract<DockBodyVM, { kind: "AgentRun" }> }) {
  return (
    <>
      <TerminalStream
        lines={body.lines}
        cursor={body.cursor}
        reconnected={body.reconnected}
        topFade
        variant="session"
        className="min-h-0 flex-1"
      />
      <Composer state={body.composer} {...body.callbacks} />
    </>
  );
}

/** The OrchestratorSurface body — War-Log + Inbox + affordances, no composer (R2). */
function OrchestratorBody({ body }: { body: Extract<DockBodyVM, { kind: "OrchestratorSurface" }> }) {
  return (
    <>
      <WarLog rows={body.warLog} />
      <DockInbox rows={body.inbox} needsYou={body.needsYou} />
    </>
  );
}

function DockBody({ body }: { body: DockBodyVM }) {
  switch (body.kind) {
    case "AgentRun":
      return <AgentRunBody body={body} />;
    case "OrchestratorSurface":
      return <OrchestratorBody body={body} />;
    default: {
      const _never: never = body;
      return _never;
    }
  }
}

export function Dock({ reach, disabled, body, variant = "column", className }: DockProps) {
  const headerTitle = body.kind === "AgentRun" ? body.runLabel : "Workspace";

  if (variant === "bar") {
    // The §29 conversation-bar strip: the Composer (AgentRun) or a compact
    // orchestrator affordance, in a short bottom region (the pull-up sheet is Phase 5).
    return (
      <section
        aria-label="Conversation"
        data-disabled={disabled || undefined}
        className={cn("flex shrink-0 flex-col gap-2 border-t border-seam bg-surface-raised px-3 py-2", className)}
      >
        {reach && (
          <Button tone="quiet" onPress={reach.onBack} className="justify-start gap-1 px-1 text-ink-tertiary">
            <Icon icon={ArrowLeft} size={14} />
            <Text variant="meta">talking to {reach.targetLabel} · back to {reach.nativeLabel}</Text>
          </Button>
        )}
        <fieldset disabled={disabled} className="m-0 flex min-w-0 flex-col gap-2 border-0 p-0">
          {body.kind === "AgentRun" ? (
            <Composer state={body.composer} {...body.callbacks} />
          ) : (
            <div className="flex items-center justify-between gap-2">
              <Text variant="meta" treatment="ink-tertiary" className="flex items-center gap-1.5">
                <Icon icon={SquareTerminal} size={14} />
                Orchestrator
              </Text>
              <Text variant="meta" treatment="ink-quaternary">
                {body.needsYou} needs you
              </Text>
            </div>
          )}
        </fieldset>
      </section>
    );
  }

  return (
    <section
      aria-label="Dock"
      data-disabled={disabled || undefined}
      className={cn(
        "flex w-[312px] shrink-0 flex-col gap-2 border-l border-seam bg-surface-raised p-4",
        className,
      )}
    >
      <DockHeader reach={reach} title={headerTitle} />
      <fieldset
        disabled={disabled}
        className="m-0 flex min-h-0 min-w-0 flex-1 flex-col gap-2 border-0 p-0"
      >
        <DockBody body={body} />
      </fieldset>
    </section>
  );
}
