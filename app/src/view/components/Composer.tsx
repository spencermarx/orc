// `Composer` — THE keystone. A presentational renderer of the 7-arm `ComposerState`
// union (the domain derives the arm; the Composer only renders it). Props = the
// `ComposerState` + a callback bag; the container binds identity. The union is
// matched exhaustively with a `never` default, so a new arm is a compile error.
//
// The "Stop removed, not disabled" rule falls out **structurally**: only the arms
// that carry a `halt` (`WorkerLive`, `Stalled`) render a Stop — there is no
// disabled Stop anywhere. `AwaitingChoice` renders **typed answer buttons** from
// `state.answers` (firing `onAnswer(PromptAnswer)`), never a free-text box; a Menu
// await with no options (BF-1, escalated) shows an honest "options pending" notice
// rather than fabricating choices or degrading to free text. Free-text arms submit
// a real `<form>`; the answer/halt/relaunch affordances are React-Aria buttons.

import type { FormEvent } from "react";
import type { PromptAnswer } from "@orc/protocol";

import { cn } from "../cn";
import type { ComposerState } from "../../domain";
import { Button, buttonVariants } from "./Button";
import { Dot } from "./Dot";
import { Icon } from "./Icon";
import { Text } from "./Text";
import { SquareTerminal } from "lucide-react";

export type ComposerCallbacks = {
  onSend?: (text: string) => void;
  onQueue?: (text: string) => void;
  onHalt?: () => void;
  onAnswer?: (answer: PromptAnswer) => void;
  onRelaunch?: () => void;
};

export type ComposerProps = { state: ComposerState } & ComposerCallbacks;

const SHELL = "flex flex-col gap-2 rounded-input border border-seam bg-surface-control p-2.5";
// The input affordance — a DASHED box (per the design reference's `.composer .box`),
// signalling an open prompt field.
const BOX = "rounded-input border border-dashed border-seam-strong px-2.5 py-2";
const TEXTAREA =
  "w-full resize-none bg-transparent text-ui text-ink placeholder:text-ink-quaternary outline-none";

/** The mono run-state line above the box (`.composer .status` in the reference). */
function StatusLine({ children }: { children: string }) {
  return (
    <Text variant="meta" className="font-mono lowercase">
      {children}
    </Text>
  );
}

/** A free-text arm — an uncontrolled `<form>` reading its dashed textarea on submit. */
function SendForm({
  status,
  label,
  submitLabel,
  onSubmit,
}: {
  status: string;
  label: string;
  submitLabel: string;
  onSubmit?: (text: string) => void;
}) {
  function handle(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const text = String(new FormData(form).get("prompt") ?? "");
    if (text.trim()) onSubmit?.(text);
    form.reset();
  }
  return (
    <form onSubmit={handle} className={SHELL}>
      <StatusLine>{status}</StatusLine>
      <div className={BOX}>
        <textarea name="prompt" aria-label={label} rows={2} placeholder={label} className={TEXTAREA} />
      </div>
      <div className="flex justify-end">
        <button type="submit" className={buttonVariants({ tone: "primary" })}>
          {submitLabel}
        </button>
      </div>
    </form>
  );
}

/** A live arm — Queue a follow-up while the agent works, with Stop shown. */
function QueueForm({ onQueue, onHalt }: { onQueue?: (t: string) => void; onHalt?: () => void }) {
  function handle(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const text = String(new FormData(form).get("prompt") ?? "");
    if (text.trim()) onQueue?.(text);
    form.reset();
  }
  return (
    <form onSubmit={handle} className={SHELL}>
      <StatusLine>working</StatusLine>
      <div className={BOX}>
        <textarea
          name="prompt"
          aria-label="Queue a follow-up"
          rows={2}
          placeholder="Queue a follow-up…"
          className={TEXTAREA}
        />
      </div>
      <div className="flex items-center justify-between">
        <Button tone="danger" aria-label="Stop the agent" onPress={() => onHalt?.()}>
          Stop
        </Button>
        <button type="submit" className={buttonVariants({ tone: "neutral" })}>
          Queue
        </button>
      </div>
    </form>
  );
}

export function Composer({
  state,
  onSend,
  onQueue,
  onHalt,
  onAnswer,
  onRelaunch,
}: ComposerProps) {
  switch (state.state) {
    case "OrchestratorDirective":
      // Affordances only — no transcript, no free-text send, no Stop.
      return (
        <div className={cn(SHELL, "flex-row items-center gap-2 text-ink-tertiary")}>
          <Icon icon={SquareTerminal} />
          <Text variant="body" treatment="ink-tertiary">
            Orchestrator — direct work from the rail; no agent transcript
          </Text>
        </div>
      );

    case "WorkerLive":
      return <QueueForm onQueue={onQueue} onHalt={onHalt} />;

    case "WorkerIdle":
      return <SendForm status="idle" label="Send a message" submitLabel="Send" onSubmit={onSend} />;

    case "AwaitingText":
      return (
        <SendForm
          status="awaiting your reply"
          label="Answer the agent"
          submitLabel="Send"
          onSubmit={onSend}
        />
      );

    case "AwaitingChoice":
      // Typed answers only — never a free-text box into a choice. An empty set
      // (a Menu await whose options aren't on the wire yet — BF-1) shows an honest
      // notice; it does NOT fabricate options or fall back to free text.
      return (
        <div className={SHELL}>
          {state.answers.length === 0 ? (
            <Text variant="body" treatment="ink-tertiary" className="flex items-center gap-2">
              <Icon icon={SquareTerminal} />
              Menu options pending — awaiting the menu choices from the agent
            </Text>
          ) : (
            <div className="flex flex-wrap gap-2">
              {state.answers.map((option) => (
                <Button
                  key={option.label}
                  tone="neutral"
                  onPress={() => onAnswer?.(option.answer)}
                >
                  {option.label}
                </Button>
              ))}
            </div>
          )}
        </div>
      );

    case "Stalled":
      // Send removed; Stop remains (the auto-respawn can be halted).
      return (
        <div className={cn(SHELL, "flex-row items-center justify-between")}>
          <Text variant="body" treatment="state-stalled" className="flex items-center gap-2">
            <Dot treatment="state-stalled" />
            Stalled — auto-respawning
          </Text>
          <Button tone="danger" aria-label="Stop the agent" onPress={() => onHalt?.()}>
            Stop
          </Button>
        </div>
      );

    case "Dead":
      // Terminal — relaunch only; no Stop (nothing to stop).
      return (
        <div className={cn(SHELL, "flex-row items-center justify-between")}>
          <Text variant="body" treatment="state-dead" className="flex items-center gap-2">
            <Dot treatment="state-dead" />
            Dead
          </Text>
          <Button tone="neutral" aria-label="Relaunch the agent" onPress={() => onRelaunch?.()}>
            Relaunch
          </Button>
        </div>
      );

    default: {
      const _never: never = state;
      return _never;
    }
  }
}
