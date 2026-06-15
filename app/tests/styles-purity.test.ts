// Styles-purity test — Tailwind-v4-only discipline. `styles.css` is the SOLE
// stylesheet and holds ONLY @import / @theme / @custom-variant / @keyframes /
// @layer base — no hand-rolled class definitions, no `[data-*]` cascade overrides
// (anti-slop "no hand-rolled CSS", enforced as a test since ESLint can't see CSS).

import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath, URL } from "node:url";

import { describe, expect, it } from "vitest";

const srcDir = fileURLToPath(new URL("../src", import.meta.url));
const css = readFileSync(fileURLToPath(new URL("../src/styles.css", import.meta.url)), "utf8");

/** Recursively list .css files under a directory. */
function cssFiles(dir: string, acc: string[] = []): string[] {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === "node_modules") continue;
    const full = `${dir}/${entry.name}`;
    if (entry.isDirectory()) cssFiles(full, acc);
    else if (entry.name.endsWith(".css")) acc.push(full);
  }
  return acc;
}

// Strip comments before structural assertions.
const stripped = css.replace(/\/\*[\s\S]*?\*\//g, "");

describe("styles.css purity (Tailwind v4 only)", () => {
  it("is the only stylesheet under src/", () => {
    const files = cssFiles(srcDir).map((f) => f.replace(`${srcDir}/`, ""));
    expect(files).toEqual(["styles.css"]);
  });

  it("declares the required structural at-rules", () => {
    expect(stripped).toContain("@theme");
    expect(stripped).toMatch(/@custom-variant\s+dark/);
    expect(stripped).toMatch(/@keyframes\s+orcblink/);
    expect(stripped).toMatch(/@layer\s+base/);
  });

  it("has no [data-*] cascade overrides", () => {
    expect(stripped).not.toContain("[data-");
  });

  it("has no hand-rolled class-selector definitions", () => {
    // A class selector opening a rule block (e.g. `.btn {` or `.a, .b {`).
    expect(stripped).not.toMatch(/(^|[}])\s*\.[\w-]+[^{};]*\{/);
  });
});
