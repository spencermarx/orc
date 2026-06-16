// `CommandTrigger` — the ⌘K affordance is a **`<button>`**, not a fake input box
// (anti-slop: ⌘K-is-a-button — there is no text-input shape to mistype into). It
// shows the command label + the ⌘K kbd hint. When handed a Rejected command
// outcome (`commandOutcomeTreatment` → `{kind:"Error", reason, treatment}`) it
// surfaces an **inline error** with the reason; `Applied`/`Duplicate` are silent
// (no outcome passed). Props-only — the domain resolved the outcome treatment.

import { Command } from "lucide-react";

import { cn } from "../cn";
import type { CommandOutcomeTreatment } from "../../domain";
import { Button } from "./Button";
import { Icon } from "./Icon";
import { Text } from "./Text";

export type CommandTriggerProps = {
  label: string;
  /** The keyboard hint shown in the kbd (defaults to ⌘K). */
  hint?: string;
  /** A resolved command outcome — only the Rejected (`Error`) arm renders inline. */
  outcome?: CommandOutcomeTreatment;
  onPress?: () => void;
  className?: string;
};

export function CommandTrigger({ label, hint = "⌘K", outcome, onPress, className }: CommandTriggerProps) {
  const error = outcome?.kind === "Error" ? outcome : null;
  return (
    <div className={cn("flex flex-col gap-1", className)}>
      <Button
        tone="quiet"
        onPress={() => onPress?.()}
        className="w-full justify-between rounded-input border border-seam bg-surface-control px-2.5 py-1.5"
      >
        <Text variant="body" treatment="ink-secondary" className="flex items-center gap-2">
          <Icon icon={Command} size={14} />
          {label}
        </Text>
        <Text variant="eyebrow" as="kbd" treatment="ink-quaternary" className="font-mono">
          {hint}
        </Text>
      </Button>
      {error && (
        <Text variant="meta" as="p" role="alert" treatment={error.treatment}>
          {error.reason}
        </Text>
      )}
    </div>
  );
}
