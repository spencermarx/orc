// `TurnEntry` — a transcript turn rendered as a **terminal entry, never a chat
// bubble** (anti-slop: no-chatbot-bubbles — no rounded speech pill, no avatar).
// Per the design reference: a **mono role label stacked above** the turn text, and
// a **green left-border accent** on "you" turns (with the role label in green).
// "You · took over" is a derived transcript tag (the human stepped into the agent's
// turn), not a Composer arm — passed as `tookOver`. Props-only.

import { cn } from "../cn";
import type { Treatment } from "../../domain";
import { Text } from "./Text";

export type TurnAuthor = "you" | "agent" | "system";

export type TurnEntryProps = {
  author: TurnAuthor;
  text: string;
  /** Override the role label (e.g. the agent's role name). */
  label?: string;
  /** The derived "You · took over" tag (human stepped into the agent turn). */
  tookOver?: boolean;
  className?: string;
};

const ROLE_TREATMENT: Record<TurnAuthor, Treatment> = {
  you: "stream-success",
  agent: "ink-tertiary",
  system: "ink-tertiary",
};

const TEXT_TREATMENT: Record<TurnAuthor, Treatment> = {
  you: "ink",
  agent: "ink-secondary",
  system: "ink-tertiary",
};

function roleLabel(author: TurnAuthor, label: string | undefined, tookOver: boolean): string {
  if (label) return label;
  if (author === "you") return tookOver ? "You · took over" : "You";
  if (author === "agent") return "Agent";
  return "System";
}

export function TurnEntry({ author, text, label, tookOver = false, className }: TurnEntryProps) {
  return (
    <div
      className={cn(
        "border-l-2 py-1 pl-2.5",
        author === "you" ? "border-live" : "border-transparent",
        className,
      )}
    >
      <Text variant="meta" treatment={ROLE_TREATMENT[author]} className="mb-0.5 block font-mono">
        {roleLabel(author, label, tookOver)}
      </Text>
      <Text
        variant="body"
        as="div"
        treatment={TEXT_TREATMENT[author]}
        className="min-w-0 whitespace-pre-wrap break-words"
      >
        {text}
      </Text>
    </div>
  );
}
