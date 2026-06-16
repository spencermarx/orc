// Golden-ANSI parser tests — pure, zero React/I/O. The parser turns raw chunk
// strings into the 3a `StreamLine[]`/`StreamSegment` shape. Each case is a small
// golden fixture: SGR color/bold/dim, a CSI split across two chunks (the tail-
// incremental path), `\r` overwrite, alt-screen enter/exit, unknown-CSI drop, the
// semantic lead-glyph lexer, and the reconnect reset.

import { describe, expect, it } from "vitest";

import { createCarry, feed, parseAll, render } from "./parser";

const ESC = String.fromCharCode(0x1b);
const csi = (body: string) => `${ESC}[${body}`;

// The semantic glyphs are built from code points so no glyph literal trips the
// `no-emoji` lint rule (the parser maps them; this asserts the mapping).
const CHECK = String.fromCodePoint(0x2713); // ✓ success
const CROSS = String.fromCodePoint(0x2715); // ✕ failure

describe("ANSI parser — SGR color / intensity to Treatment + emphasis", () => {
  it("maps basic SGR colors to the domain Treatment tones and resets on 0", () => {
    const { lines } = parseAll([`${csi("32m")}ok${csi("0m")} plain\n`]);
    expect(lines).toEqual([
      {
        id: "L0",
        segments: [
          { text: "ok", tone: "stream-success" },
          { text: " plain" },
        ],
      },
    ]);
  });

  it("carries bold/dim as emphasis and returns to normal on 22", () => {
    const { lines } = parseAll([`${csi("1m")}bold${csi("22m")} normal ${csi("2m")}dim\n`]);
    expect(lines[0]?.segments).toEqual([
      { text: "bold", emphasis: "bold" },
      { text: " normal " },
      { text: "dim", emphasis: "dim" },
    ]);
  });

  it("a default-foreground (39) closes an open color without changing intensity", () => {
    const { lines } = parseAll([`${csi("31m")}err${csi("39m")}clear\n`]);
    expect(lines[0]?.segments).toEqual([
      { text: "err", tone: "status-blocked" },
      { text: "clear" },
    ]);
  });
});

describe("ANSI parser — incremental tail parsing", () => {
  it("parses a CSI sequence split across two chunks", () => {
    const carry = createCarry();
    // The SGR `ESC[3` arrives in chunk 1; `1mred` completes it in chunk 2.
    feed(carry, [`hi ${ESC}[3`]);
    feed(carry, [`1mred\n`]);
    expect(render(carry).lines).toEqual([
      { id: "L0", segments: [{ text: "hi " }, { text: "red", tone: "status-blocked" }] },
    ]);
  });

  it("re-parses only the appended tail and keeps stable ids for prior lines", () => {
    const carry = createCarry();
    feed(carry, ["one\n", "two\n"]);
    const before = render(carry).lines;
    expect(before.map((l) => l.id)).toEqual(["L0", "L1"]);

    // Append a single new chunk — prior lines keep their ids (non-index, stable).
    feed(carry, ["three\n"]);
    const after = render(carry).lines;
    expect(after.map((l) => l.id)).toEqual(["L0", "L1", "L2"]);
    expect(after[0]).toBe(before[0]); // the L0 object is untouched by the tail parse
    expect(after.at(-1)).toEqual({ id: "L2", segments: [{ text: "three" }] });
  });

  it("incremental feeding equals a single-shot parse of the whole stream", () => {
    const chunks = [`${csi("32m")}${CHECK} `, "engine::fold ok\n", "next line\n"];
    const carry = createCarry();
    for (const c of chunks) feed(carry, [c]);
    expect(render(carry).lines).toEqual(parseAll(chunks).lines);
  });
});

describe("ANSI parser — cursor control + overwrite", () => {
  it("`\\r` overwrites the in-progress line (spinner frames never linger)", () => {
    // A spinner ticks with `\r`, then clears the line, then prints the real output.
    const { lines } = parseAll([`\r- thinking 1\r- thinking 2\r${csi("2K")}done\n`]);
    expect(lines).toEqual([{ id: "L0", segments: [{ text: "done" }] }]);
  });

  it("tracks cursor show/hide via `CSI ?25h`/`?25l`", () => {
    expect(parseAll([`${csi("?25l")}x`]).cursorVisible).toBe(false);
    expect(parseAll([`${csi("?25l")}${csi("?25h")}x`]).cursorVisible).toBe(true);
    expect(parseAll(["plain"]).cursorVisible).toBe(true); // default visible
  });
});

describe("ANSI parser — alt-screen", () => {
  it("alt-screen enter clears the buffer; exit preserves the accumulated output", () => {
    const enter = `${csi("?1049h")}${csi("2J")}${csi("H")}`;
    const exit = `${csi("?1049l")}`;
    const { lines } = parseAll([`pre-alt junk\n${enter}real output\n${exit}`]);
    // The pre-alt line is discarded on enter; the alt-screen output survives the exit.
    expect(lines).toEqual([{ id: "L1", segments: [{ text: "real output" }] }]);
  });
});

describe("ANSI parser — unknown sequences never leak", () => {
  it("consumes-and-drops an unknown CSI (cursor move) without leaking escape bytes", () => {
    const { lines } = parseAll([`a${csi("5;10H")}b${csi("2A")}c\n`]);
    expect(lines).toEqual([{ id: "L0", segments: [{ text: "abc" }] }]);
  });

  it("drops an OSC (window-title) sequence terminated by BEL", () => {
    const bel = String.fromCharCode(0x07);
    const { lines } = parseAll([`${ESC}]0;my title${bel}visible\n`]);
    expect(lines).toEqual([{ id: "L0", segments: [{ text: "visible" }] }]);
  });

  it("drops the terminal bell without emitting a character", () => {
    const bel = String.fromCharCode(0x07);
    const { lines } = parseAll([`ding${bel}\n`]);
    expect(lines).toEqual([{ id: "L0", segments: [{ text: "ding" }] }]);
  });
});

describe("ANSI parser — semantic lead-glyph lexer", () => {
  it("splits a known lead glyph + space into its own toned segment", () => {
    const { lines } = parseAll([
      "$ cargo test --workspace\n",
      `${CHECK} engine::fold ok\n`,
      `${CROSS} engine::review failed\n`,
    ]);
    expect(lines).toEqual([
      {
        id: "L0",
        segments: [
          { text: "$ ", tone: "primary-action" },
          { text: "cargo test --workspace" },
        ],
      },
      {
        id: "L1",
        segments: [
          { text: `${CHECK} `, tone: "stream-success" },
          { text: "engine::fold ok" },
        ],
      },
      {
        id: "L2",
        segments: [
          { text: `${CROSS} `, tone: "status-blocked" },
          { text: "engine::review failed" },
        ],
      },
    ]);
  });

  it("does NOT reclassify a glyph the line did not lead with, nor an already-toned lead", () => {
    // `$HOME` — the `$` is not followed by a space, so it stays plain text.
    expect(parseAll(["echo $HOME\n"]).lines[0]?.segments).toEqual([{ text: "echo $HOME" }]);
    // An SGR-toned first segment is never glyph-reclassified.
    expect(parseAll([`${csi("34m")}$ blue\n`]).lines[0]?.segments).toEqual([
      { text: "$ blue", tone: "status-reviewing" },
    ]);
  });
});

describe("ANSI parser — trailing blank rows (captured-screen padding) are trimmed", () => {
  it("drops the empty bottom rows of a full-height capture so the tail is visible content", () => {
    // tmux `capture-pane` yields a full-height screen: content at top, blank padding below.
    const { lines } = parseAll(["fake-agent ready\n$ run\n\n\n\n\n"]);
    expect(lines).toEqual([
      { id: "L0", segments: [{ text: "fake-agent ready" }] },
      { id: "L1", segments: [{ text: "$ ", tone: "primary-action" }, { text: "run" }] },
    ]);
  });

  it("keeps interior blank lines (only the trailing run is trimmed)", () => {
    const { lines } = parseAll(["a\n\nb\n\n\n"]);
    expect(lines.map((l) => l.segments[0]?.text ?? "")).toEqual(["a", "", "b"]);
  });
});

describe("ANSI parser — reconnect reset", () => {
  it("a fresh carry after a reconnect drops the pre-gap carry (no fabricated scrollback)", () => {
    // Simulate the hook's reconnect handling: an open SGR + partial line, then reset.
    const carry = createCarry();
    feed(carry, [`${csi("31m")}partial pre-gap`]);
    expect(render(carry).lines.length).toBe(1);

    // On `reconnected`, the hook discards the carry and re-parses the post-gap tail.
    const reset = createCarry();
    feed(reset, ["fresh line\n"]);
    expect(render(reset).lines).toEqual([{ id: "L0", segments: [{ text: "fresh line" }] }]);
  });
});
