// Proves the anti-slop lint tier is LIVE — each rule fires on a violating snippet
// and stays silent on token-correct code. The mirror of the dep-cruiser negative
// fixtures: a lint rule nobody can demonstrate catching anything is a vacuous gate.

import { Linter } from "eslint";
import { describe, expect, it } from "vitest";

import antiSlop from "../eslint-rules/anti-slop";

const linter = new Linter();

function lint(code: string, rule: string): string[] {
  const messages = linter.verify(code, [
    {
      plugins: { "anti-slop": antiSlop },
      languageOptions: { ecmaVersion: "latest", sourceType: "module" },
      rules: { [`anti-slop/${rule}`]: "error" },
    },
  ]);
  return messages.map((m) => m.ruleId ?? "");
}

const fires = (code: string, rule: string) => lint(code, rule).includes(`anti-slop/${rule}`);

describe("anti-slop lint tier (the rules fire)", () => {
  it("no-raw-color flags hex / rgb / arbitrary color utilities / raw-tier tokens", () => {
    expect(fires('const c = "#1a1a1d";', "no-raw-color")).toBe(true);
    expect(fires('const c = "rgb(10,10,11)";', "no-raw-color")).toBe(true);
    expect(fires('const c = "bg-[#0a0a0b]";', "no-raw-color")).toBe(true);
    // The raw palette tier is off-limits to components (inline-style leak path).
    expect(fires('const s = { color: "var(--palette-green)" };', "no-raw-color")).toBe(true);
    expect(fires('const c = "var(--palette-red)";', "no-raw-color")).toBe(true);
    // …but the semantic tier is fine.
    expect(fires('const s = { color: "var(--color-ink)" };', "no-raw-color")).toBe(false);
  });

  it("green-discipline flags any green reference outside the role-doors", () => {
    expect(fires('const c = "#5bd06b";', "green-discipline")).toBe(true);
    expect(fires('const c = "text-green-500";', "green-discipline")).toBe(true);
  });

  it("no-glow flags shadow glow utilities", () => {
    expect(fires('const c = "shadow-lg";', "no-glow")).toBe(true);
    expect(fires('const c = "shadow-[0_0_8px]";', "no-glow")).toBe(true);
  });

  it("no-oversized-type flags off-scale / arbitrary font sizes", () => {
    expect(fires('const c = "text-2xl";', "no-oversized-type")).toBe(true);
    expect(fires('const c = "text-[13px]";', "no-oversized-type")).toBe(true);
  });

  it("no-mono-everything flags font-mono", () => {
    expect(fires('const c = "font-mono";', "no-mono-everything")).toBe(true);
  });

  it("no-emoji flags emoji and the ● glyph", () => {
    expect(fires('const c = "ship it 🚀";', "no-emoji")).toBe(true);
    expect(fires('const c = "●";', "no-emoji")).toBe(true);
  });

  it("stays silent on token-correct code", () => {
    const clean = 'const c = "bg-surface-panel text-ink border-seam rounded-panel text-screen-title bg-live";';
    for (const rule of [
      "no-raw-color",
      "green-discipline",
      "no-glow",
      "no-oversized-type",
      "no-mono-everything",
      "no-emoji",
    ]) {
      expect(fires(clean, rule)).toBe(false);
    }
  });
});
