// Proves the table-stakes React lint baseline is LIVE — `react-hooks/rules-of-hooks`
// fires on a violation (the frontend-architecture-enforcement scenario explicitly
// lists "a rules-of-hooks violation → lint fails CI") and stays silent on correct
// hook usage. (jsx-a11y is exercised via the real `eslint .` run over `src/**/*.tsx`.)

import { Linter, type ESLint } from "eslint";
import reactHooksPlugin from "eslint-plugin-react-hooks";
import { describe, expect, it } from "vitest";

const linter = new Linter();
// react-hooks' own types expose a `configs.flat` shape that doesn't satisfy
// ESLint's strict `Plugin` index signature; narrow at this one boundary.
const reactHooks = reactHooksPlugin as unknown as ESLint.Plugin;

function ruleIds(code: string): string[] {
  return linter
    .verify(code, [
      {
        plugins: { "react-hooks": reactHooks },
        languageOptions: { ecmaVersion: "latest", sourceType: "module" },
        rules: { "react-hooks/rules-of-hooks": "error" },
      },
    ])
    .map((m) => m.ruleId ?? "");
}

describe("react-hooks baseline (rules-of-hooks fires)", () => {
  it("flags a hook called conditionally", () => {
    const bad = `function Component() { if (cond) { useState(0); } return null; }`;
    expect(ruleIds(bad)).toContain("react-hooks/rules-of-hooks");
  });

  it("stays silent on a hook called at the top level", () => {
    const ok = `function Component() { const [n] = useState(0); return n; }`;
    expect(ruleIds(ok)).not.toContain("react-hooks/rules-of-hooks");
  });
});
