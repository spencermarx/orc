// The terminal-stream **block** — presentational only. Props are **already-parsed**
// lines (segments carrying their SGR tone/emphasis + any glyph chars as text), a
// cursor flag, a tone (`attention` → the §17.1 amber tint), a top-fade flag, a
// `reconnected` seam flag, and a `bead`/`session` variant. It renders the mono
// stream, the `orcblink` cursor, the top fade, and an **honest reconnected seam**.
//
// It contains NO ANSI/alt-screen parser and NO stream ring — those are gateway/
// hooks logic (3b). The block only renders what it is handed; in particular, on
// `reconnected` it shows the seam (ephemeral bytes were lost), never a fabricated
// complete scrollback.

import { cn } from "../cn";
import { roleClasses } from "../roles";
import type { Treatment } from "../../domain";
import { Text } from "./Text";

export type StreamEmphasis = "normal" | "bold" | "dim";

/** One SGR-styled run of text within a line (the parser in 3b produces these). */
export type StreamSegment = {
  text: string;
  /** The segment's role color (a parsed SGR color), if any. */
  tone?: Treatment;
  emphasis?: StreamEmphasis;
};

export type StreamLine = {
  /** A stable id (literal in fixtures — never an index/relative clock that would diff). */
  id: string;
  segments: readonly StreamSegment[];
};

export type StreamTone = "default" | "attention";
export type StreamVariant = "bead" | "session";

export type TerminalStreamProps = {
  lines: readonly StreamLine[];
  /** Show the blinking block cursor at the end of the stream. */
  cursor?: boolean;
  /** `attention` paints the §17.1 amber tint (a bead needs you). */
  tone?: StreamTone;
  topFade?: boolean;
  /** Honest recovery: the ephemeral pre-reconnect bytes are gone — show the seam. */
  reconnected?: boolean;
  variant?: StreamVariant;
  className?: string;
};

const EMPHASIS: Record<StreamEmphasis, string> = {
  normal: "",
  bold: "font-strong",
  dim: "opacity-60",
};

export function TerminalStream({
  lines,
  cursor,
  tone = "default",
  topFade,
  reconnected,
  variant = "session",
  className,
}: TerminalStreamProps) {
  return (
    <div
      className={cn(
        "relative overflow-hidden rounded-panel font-mono text-term leading-relaxed text-ink-secondary",
        tone === "attention" ? "bg-attention-tint" : "bg-surface-terminal",
        variant === "bead" ? "p-2" : "p-3",
        className,
      )}
    >
      {topFade && (
        <div
          aria-hidden
          className="pointer-events-none absolute inset-x-0 top-0 h-6 bg-gradient-to-b from-surface-terminal to-transparent"
        />
      )}

      {reconnected && (
        <Text variant="eyebrow" treatment="seam-reconnect" className="mb-1 flex items-center gap-2">
          <span aria-hidden className="h-px flex-1 bg-seam-reconnect/40" />
          reconnected — earlier output not retained
          <span aria-hidden className="h-px flex-1 bg-seam-reconnect/40" />
        </Text>
      )}

      {lines.length === 0 ? (
        <div className="text-ink-quaternary">no output yet</div>
      ) : (
        <div className="whitespace-pre-wrap break-words">
          {lines.map((line) => (
            <div key={line.id}>
              {line.segments.map((seg, i) => (
                <span
                  key={i}
                  className={cn(
                    seg.tone ? roleClasses(seg.tone).text : undefined,
                    seg.emphasis && EMPHASIS[seg.emphasis],
                  )}
                >
                  {seg.text}
                </span>
              ))}
            </div>
          ))}
        </div>
      )}

      {cursor && (
        <span
          aria-hidden
          data-testid="cursor"
          className="ml-0.5 inline-block h-[1.1em] w-[0.55em] translate-y-[0.15em] bg-stream-success align-baseline motion-safe:animate-blink"
        />
      )}
    </div>
  );
}
