// @vitest-environment jsdom
//
// The terminal-stream block is presentational: it renders the parsed lines it is
// handed (incl. the semantic glyphs), and on `reconnected` it shows an honest seam
// rather than synthesizing the lost scrollback.

import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { TerminalStream } from "./TerminalStream";
import { STREAMING_LINES } from "./__fixtures__/stream-fixtures";

describe("TerminalStream", () => {
  it("renders the parsed lines (incl. their semantic glyphs) verbatim", () => {
    render(<TerminalStream lines={STREAMING_LINES} />);
    expect(screen.getByText(/cargo test --workspace/)).toBeDefined();
    // The success glyph flows through as text data, not authored into the component.
    expect(screen.getByText(/engine::fold ok/)).toBeDefined();
  });

  it("shows the reconnected seam, not a fabricated complete buffer", () => {
    render(<TerminalStream lines={STREAMING_LINES} reconnected />);
    expect(screen.getByText(/earlier output not retained/i)).toBeDefined();
  });

  it("renders an empty state when there are no lines", () => {
    render(<TerminalStream lines={[]} />);
    expect(screen.getByText(/no output yet/i)).toBeDefined();
  });

  it("shows the blinking cursor only when asked", () => {
    const { rerender } = render(<TerminalStream lines={STREAMING_LINES} cursor />);
    expect(screen.getByTestId("cursor")).toBeDefined();
    rerender(<TerminalStream lines={STREAMING_LINES} />);
    expect(screen.queryByTestId("cursor")).toBeNull();
  });
});
