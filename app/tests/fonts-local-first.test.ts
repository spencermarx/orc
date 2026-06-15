// Local-first fonts test — guards the design-tokens "Fonts are self-hosted"
// scenario ("the app renders its type offline, with no CDN request"). Asserts the
// stylesheet + entry + HTML carry no remote font reference, and that the vendored
// @fontsource packages are the source of truth.

import { readFileSync } from "node:fs";
import { fileURLToPath, URL } from "node:url";

import { describe, expect, it } from "vitest";

const read = (rel: string) => readFileSync(fileURLToPath(new URL(rel, import.meta.url)), "utf8");

const styles = read("../src/styles.css");
const main = read("../src/main.tsx");
const indexHtml = read("../index.html");

// Any remote-origin reference (CDN font hosts, or a remote @import url(...)).
const REMOTE = /googleapis|gstatic|fonts\.bunny|use\.typekit|@import\s+url\(\s*["']?https?:/i;

describe("fonts are local-first (no CDN)", () => {
  it("styles.css has no remote font import", () => {
    expect(styles).not.toMatch(REMOTE);
  });

  it("the HTML entry has no remote font link/import", () => {
    expect(indexHtml).not.toMatch(REMOTE);
    expect(indexHtml).not.toMatch(/<link[^>]+fonts/i);
  });

  it("fonts come from the vendored @fontsource packages", () => {
    expect(main).toMatch(/@fontsource-variable\/inter/);
    expect(main).toMatch(/@fontsource-variable\/jetbrains-mono/);
  });

  it("the font-family tokens reference the self-hosted families", () => {
    expect(styles).toMatch(/--font-sans:\s*"Inter Variable"/);
    expect(styles).toMatch(/--font-mono:\s*"JetBrains Mono Variable"/);
  });
});
