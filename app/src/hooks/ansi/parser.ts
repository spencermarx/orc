// The hand-rolled, pure-TS SGR/CSI ANSI/alt-screen parser — a **hooks-layer-owned**
// module (called by `useAgentStream`), NOT xterm.js (a ~250KB emulator that owns its
// own DOM) and NOT ansi-to-html (HTML → `dangerouslySetInnerHTML`/XSS). It turns the
// gateway's raw `AgentStreamRing.chunks` (strings) into the frozen 3a
// `StreamLine[]`/`StreamSegment` shape — segments with an SGR-derived `Treatment`
// tone + emphasis, the semantic lead-glyph lexer, cursor visibility, and alt-screen.
//
// PLACEMENT: this is presentation-derivation (bytes → renderable segments), so it
// lives in the hooks layer — NOT the byte-honest gateway (`chunks` stays raw), NOT
// orchestration `domain/`, NOT the props-only view. It imports the domain `Treatment`
// *type* and the 3a `StreamLine`/`StreamSegment` *types* only.
//
// SCOPE (YAGNI): the SGR color/intensity, the semantic glyph lexer, cursor show/hide,
// and alt-screen (`CSI ?1049h/l`) that Orc's harnesses emit. Every unknown CSI/OSC is
// **consumed and dropped** — escape bytes never leak into a rendered segment.
//
// INCREMENTAL: a `Carry` holds the open SGR style, the partial trailing line, a
// partial escape split across chunk boundaries, the alt-screen depth, cursor
// visibility, and a monotonic line-seq for **stable non-index ids**. `feed` folds only
// the appended chunks (O(new bytes)); the completed-line buffer is bounded.

import type { Treatment } from "../../domain";
import type { StreamEmphasis, StreamLine, StreamSegment } from "../../view";

const ESC = String.fromCharCode(0x1b);

/** The completed-line buffer cap — mirrors the gateway's ephemeral ring capacity. */
export const MAX_LINES = 2000;

/**
 * The per-run carried parser state. Mutated in place by `feed` (it lives in a hook
 * ref, never React state) and read by `render`.
 */
export type Carry = {
  /** The next stable line id counter (monotonic; survives line eviction). */
  seq: number;
  /** Finalized lines (bounded to `MAX_LINES`; oldest evicted). */
  completed: StreamLine[];
  /** Flushed segments of the in-progress (un-newlined) line. */
  open: StreamSegment[];
  /** The current text run not yet flushed into a segment. */
  buf: string;
  /** The open SGR foreground tone (a `Treatment`), or `undefined` for default ink. */
  tone: Treatment | undefined;
  /** The open SGR intensity. */
  emphasis: StreamEmphasis;
  /** A partial escape sequence carried across a chunk boundary. */
  esc: string;
  /** Alt-screen nesting depth (`CSI ?1049h` enter / `?1049l` exit). */
  altDepth: number;
  /** Cursor visibility (`CSI ?25h`/`?25l`); terminals default to visible. */
  cursorVisible: boolean;
};

/** A fresh parser carry (a fold's zero value, and the reconnect reset). */
export function createCarry(): Carry {
  return {
    seq: 0,
    completed: [],
    open: [],
    buf: "",
    tone: undefined,
    emphasis: "normal",
    esc: "",
    altDepth: 0,
    cursorVisible: true,
  };
}

export type ParseOutput = {
  lines: StreamLine[];
  cursorVisible: boolean;
};

// ── SGR → Treatment. Only the basic + bright palette Orc's harnesses emit; extended
// 256/truecolor params are consumed (so they never leak) but not color-mapped. ─────
const SGR_COLOR: Readonly<Record<number, Treatment>> = {
  30: "ink-tertiary",
  90: "ink-tertiary",
  31: "status-blocked",
  91: "status-blocked",
  32: "stream-success",
  92: "stream-success",
  33: "state-awaiting",
  93: "state-awaiting",
  34: "status-reviewing",
  94: "status-reviewing",
  35: "status-resolving",
  95: "status-resolving",
  36: "status-reviewing",
  96: "status-reviewing",
  37: "ink-secondary",
  97: "ink",
};

// ── The semantic lead-glyph lexer, keyed by code point so no glyph literal ever
// appears in this (linted) source. A line whose first untoned segment begins with one
// of these followed by a space gets the glyph split off with its own tone. ──────────
const LEAD_GLYPH: ReadonlyMap<number, Treatment> = new Map([
  [0x24, "primary-action"], //  $  shell prompt
  [0x203a, "ink-tertiary"], //  ›  progress marker
  [0x2713, "stream-success"], //  ✓  success
  [0x21, "state-awaiting"], //  !  caution
  [0x26a0, "state-awaiting"], //  ⚠  warning
  [0x2715, "status-blocked"], //  ✕  failure
]);

/** Build a segment, omitting `tone`/`emphasis` when they carry no signal (fixture shape). */
function seg(text: string, tone: Treatment | undefined, emphasis: StreamEmphasis): StreamSegment {
  const s: StreamSegment = { text };
  if (tone !== undefined) s.tone = tone;
  if (emphasis !== "normal") s.emphasis = emphasis;
  return s;
}

/** Flush the open text run into a segment (no-op when empty). */
function flush(carry: Carry): void {
  if (carry.buf.length > 0) {
    carry.open.push(seg(carry.buf, carry.tone, carry.emphasis));
    carry.buf = "";
  }
}

function setTone(carry: Carry, tone: Treatment | undefined): void {
  if (carry.tone !== tone) {
    flush(carry);
    carry.tone = tone;
  }
}

function setEmphasis(carry: Carry, emphasis: StreamEmphasis): void {
  if (carry.emphasis !== emphasis) {
    flush(carry);
    carry.emphasis = emphasis;
  }
}

function resetStyle(carry: Carry): void {
  if (carry.tone !== undefined || carry.emphasis !== "normal") {
    flush(carry);
    carry.tone = undefined;
    carry.emphasis = "normal";
  }
}

/** Apply the lead-glyph split to a line's segments (only an untoned glyph+space lead). */
function applyLeadGlyph(segments: readonly StreamSegment[]): StreamSegment[] {
  const first = segments[0];
  if (first === undefined || first.tone !== undefined) return [...segments];
  const text = first.text;
  if (text.length < 2 || text[1] !== " ") return [...segments];
  const cp = text.codePointAt(0);
  if (cp === undefined) return [...segments];
  const glyphTone = LEAD_GLYPH.get(cp);
  if (glyphTone === undefined) return [...segments];
  const head = seg(text.slice(0, 2), glyphTone, first.emphasis ?? "normal");
  const restText = text.slice(2);
  const rest: StreamSegment[] = restText
    ? [seg(restText, undefined, first.emphasis ?? "normal"), ...segments.slice(1)]
    : segments.slice(1);
  return [head, ...rest];
}

/** Finalize a line from its flushed segments, applying the glyph lexer + a stable id. */
function finalizeLine(segments: readonly StreamSegment[], id: number): StreamLine {
  return { id: `L${id}`, segments: applyLeadGlyph(segments) };
}

function endLine(carry: Carry): void {
  flush(carry);
  carry.completed.push(finalizeLine(carry.open, carry.seq));
  if (carry.completed.length > MAX_LINES) carry.completed.shift();
  carry.seq += 1;
  carry.open = [];
}

/** `\r` / erase-line — overwrite the in-progress line (SGR style persists). */
function resetLine(carry: Carry): void {
  carry.open = [];
  carry.buf = "";
}

/** Erase-display / alt-screen enter — clear the visible buffer (SGR style persists). */
function clearAll(carry: Carry): void {
  carry.completed = [];
  carry.open = [];
  carry.buf = "";
}

function applySgr(carry: Carry, params: string): void {
  const codes = params === "" ? [0] : params.split(";").map((p) => (p === "" ? 0 : Number(p)));
  let i = 0;
  while (i < codes.length) {
    const n = codes[i] ?? 0;
    if (n === 0) resetStyle(carry);
    else if (n === 1) setEmphasis(carry, "bold");
    else if (n === 2) setEmphasis(carry, "dim");
    else if (n === 22) setEmphasis(carry, "normal");
    else if (n === 39) setTone(carry, undefined);
    else if (n === 38 || n === 48) {
      // Extended color: consume its trailing params (`5;n` or `2;r;g;b`) so they never
      // leak as text; the color itself is not mapped (YAGNI — beyond the basic palette).
      const mode = codes[i + 1];
      if (mode === 5) i += 2;
      else if (mode === 2) i += 4;
    } else {
      const tone = SGR_COLOR[n];
      if (tone !== undefined) setTone(carry, tone);
      // Every other SGR code (italic/underline/blink/…) is ignored.
    }
    i += 1;
  }
}

function handleCsi(carry: Carry, params: string, final: string): void {
  if (final === "m") {
    applySgr(carry, params);
    return;
  }
  if (final === "h" || final === "l") {
    if (!params.startsWith("?")) return; // public mode — consumed-and-dropped
    const on = final === "h";
    for (const mode of params.slice(1).split(";")) {
      if (mode === "1049" || mode === "1047" || mode === "47") {
        // Alt-screen enter clears (discarding pre-alt junk); exit preserves the last
        // output (we render the accumulated transcript, never a fabricated scrollback).
        if (on) {
          carry.altDepth += 1;
          clearAll(carry);
        } else if (carry.altDepth > 0) {
          carry.altDepth -= 1;
        }
      } else if (mode === "25") {
        carry.cursorVisible = on;
      }
      // Bracketed paste (2004) + every other private mode — consumed-and-dropped.
    }
    return;
  }
  if (final === "J") {
    clearAll(carry); // erase display
    return;
  }
  if (final === "K") {
    resetLine(carry); // erase line
    return;
  }
  // Cursor moves (H/A/B/C/D/f), scroll regions, etc. — consumed-and-dropped.
}

/** Fold one raw chunk into the carry (continuing any escape split across the boundary). */
function feedChunk(carry: Carry, chunk: string): void {
  const s = carry.esc + chunk;
  carry.esc = "";
  const len = s.length;
  let i = 0;
  while (i < len) {
    const ch = s[i] as string;
    if (ch === ESC) {
      const next = s[i + 1];
      if (next === undefined) {
        carry.esc = s.slice(i); // a lone trailing ESC → carry to the next chunk
        return;
      }
      if (next === "[") {
        // CSI — scan parameter/intermediate bytes (0x20–0x3F) to the final byte (0x40–0x7E).
        let j = i + 2;
        while (j < len) {
          const c = s.charCodeAt(j);
          if (c >= 0x20 && c <= 0x3f) {
            j += 1;
            continue;
          }
          break;
        }
        if (j >= len) {
          carry.esc = s.slice(i); // incomplete CSI → carry to the next chunk
          return;
        }
        handleCsi(carry, s.slice(i + 2, j), s[j] as string);
        i = j + 1;
        continue;
      }
      if (next === "]") {
        // OSC (e.g. a window-title set) — runs to BEL or ST (`ESC \`); drop, never leak.
        let j = i + 2;
        let terminated = false;
        while (j < len) {
          const c = s.charCodeAt(j);
          if (c === 0x07) {
            j += 1;
            terminated = true;
            break;
          }
          if (c === 0x1b && s[j + 1] === "\\") {
            j += 2;
            terminated = true;
            break;
          }
          j += 1;
        }
        if (!terminated) {
          carry.esc = s.slice(i); // incomplete OSC → carry to the next chunk
          return;
        }
        i = j;
        continue;
      }
      // Any other escape (charset select `ESC(`, single-char escapes) — drop ESC + byte.
      i += 2;
      continue;
    }
    if (ch === "\n") {
      endLine(carry);
      i += 1;
      continue;
    }
    if (ch === "\r") {
      resetLine(carry);
      i += 1;
      continue;
    }
    const code = s.charCodeAt(i);
    if (code === 0x07 || code === 0x08) {
      i += 1; // BEL / backspace — control bytes, never leaked as text
      continue;
    }
    carry.buf += ch;
    i += 1;
  }
}

/** Fold the appended chunks into the carry (the incremental tail-only path). */
export function feed(carry: Carry, chunks: readonly string[]): void {
  for (const chunk of chunks) feedChunk(carry, chunk);
}

/** Whether a line carries no visible text (an empty row — e.g. a captured screen's padding). */
function isBlankLine(line: StreamLine): boolean {
  return line.segments.every((s) => s.text.trim() === "");
}

/** Read the carry's renderable lines (the completed buffer + the in-progress line). */
export function render(carry: Carry): ParseOutput {
  const lines = carry.completed.slice();
  if (carry.open.length > 0 || carry.buf.length > 0) {
    const segments = carry.buf
      ? [...carry.open, seg(carry.buf, carry.tone, carry.emphasis)]
      : [...carry.open];
    lines.push(finalizeLine(segments, carry.seq));
  }
  // Trim trailing blank rows — a terminal view never shows the empty bottom padding
  // of a captured screen (tmux `capture-pane` snapshots are full-height) and a raw
  // stream's trailing newlines carry no visible content either. Interior blanks stay.
  let end = lines.length;
  while (end > 0 && isBlankLine(lines[end - 1] as StreamLine)) end -= 1;
  return {
    lines: end === lines.length ? lines : lines.slice(0, end),
    cursorVisible: carry.cursorVisible,
  };
}

/** Parse a complete chunk list from scratch (the test/one-shot convenience). */
export function parseAll(chunks: readonly string[]): ParseOutput {
  const carry = createCarry();
  feed(carry, chunks);
  return render(carry);
}
