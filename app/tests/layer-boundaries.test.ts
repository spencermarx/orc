// Negative-fixture test — proves the four-layer dependency-cruiser gate is LIVE.
//
// A rule over near-empty folders is vacuous. So we run the EXACT production
// ruleset (`.dependency-cruiser.cjs`) against intentionally-illegal fixtures and
// assert EVERY forbidden rule fires on its violation, while the legal seeds
// (view→domain *type*, non-gateway→protocol *type*) pass. (The everyday CLI lane
// excludes these fixtures; this test is the thing that keeps the gate honest.)

import { createRequire } from "node:module";

import { cruise, type ICruiseResult } from "dependency-cruiser";
import { describe, expect, it } from "vitest";

const require = createRequire(import.meta.url);
const config = require("../.dependency-cruiser.cjs") as {
  forbidden: { name: string }[];
  options: Record<string, unknown>;
};

// Reuse the EXACT production rules + options, but drop the production `exclude`
// (which hides `__fixtures__` — and would also hide the node_modules dependency
// EDGE we need the `no-*-in-*` rules to see). `doNotFollow: node_modules` is kept,
// so we record the edges without analyzing the packages' internals.
const { exclude: _productionExclude, ...baseOptions } = config.options;

async function cruiseFixtures(paths: string[]): Promise<ICruiseResult> {
  const result = await cruise(paths, {
    ...baseOptions,
    ruleSet: { forbidden: config.forbidden as never },
    // The programmatic API only applies rules when `validate` is set (the CLI
    // sets this implicitly whenever a ruleset is present).
    validate: true,
    outputType: "json",
  });
  return JSON.parse(result.output as string) as ICruiseResult;
}

const violatedRules = (output: ICruiseResult, fromMatch: string): string[] =>
  output.summary.violations.filter((v) => v.from.includes(fromMatch)).map((v) => v.rule.name);

// Every forbidden rule ↔ the fixture that must trip it. Covers all 7 rules — incl.
// `gateway-sole-protocol-value-importer`, which production code can't yet trigger
// (the protocol barrel is `export type *`) but is provably live via a namespace
// VALUE import here.
const NEGATIVE_FIXTURES: ReadonlyArray<{ rule: string; file: string }> = [
  { rule: "no-react-in-domain", file: "src/domain/__fixtures__/imports-react.ts" },
  { rule: "no-tanstack-in-domain", file: "src/domain/__fixtures__/imports-tanstack.ts" },
  { rule: "no-gateway-in-domain", file: "src/domain/__fixtures__/imports-gateway.ts" },
  { rule: "no-gateway-in-view", file: "src/view/__fixtures__/imports-gateway.ts" },
  { rule: "no-tanstack-in-view", file: "src/view/__fixtures__/imports-tanstack.ts" },
  { rule: "no-hooks-in-view", file: "src/view/__fixtures__/imports-hooks.ts" },
  { rule: "no-tanstack-in-hooks", file: "src/hooks/__fixtures__/imports-tanstack.ts" },
  { rule: "no-tanstack-query-anywhere", file: "src/hooks/__fixtures__/imports-tanstack-query.ts" },
  { rule: "no-zustand-anywhere", file: "src/hooks/__fixtures__/imports-zustand.ts" },
  { rule: "view-imports-domain-types-only", file: "src/view/__fixtures__/imports-domain-value.ts" },
  {
    rule: "gateway-sole-protocol-value-importer",
    file: "src/hooks/__fixtures__/imports-protocol-value.ts",
  },
];

const LEGAL_FIXTURES: ReadonlyArray<{ file: string }> = [
  { file: "src/view/__fixtures__/imports-domain-type.ts" }, // view → domain *type*
  { file: "src/hooks/__fixtures__/imports-protocol-type.ts" }, // non-gateway → protocol *type*
];

describe("four-layer boundaries (dependency-cruiser)", () => {
  it("every forbidden rule has a fixture that exists for it", () => {
    const covered = new Set(NEGATIVE_FIXTURES.map((f) => f.rule));
    const declared = new Set(config.forbidden.map((r) => r.name));
    expect(covered).toEqual(declared);
  });

  for (const { rule, file } of NEGATIVE_FIXTURES) {
    it(`flags ${rule}`, async () => {
      const output = await cruiseFixtures([file]);
      expect(violatedRules(output, file)).toContain(rule);
    });
  }

  for (const { file } of LEGAL_FIXTURES) {
    it(`permits the legal seed ${file.split("/").pop()}`, async () => {
      const output = await cruiseFixtures([file]);
      expect(violatedRules(output, file)).toHaveLength(0);
    });
  }

  it("keeps the real src/ tree clean under the production gate", async () => {
    const output = await cruiseFixtures(["src/domain", "src/gateway", "src/hooks", "src/view"]);
    // Mirror the production `exclude`: `__fixtures__`, `*.stories.tsx`, and tests
    // are dev/test scaffolding (a story MAY call domain *values* to build fixtures
    // — `statusToChip`/`railNodeStates`/`costFigureLabel` — while shipped
    // components stay type-only). Only the real, shipped modules must be clean.
    const SCAFFOLDING = /__fixtures__|\.stories\.tsx$|\.test\.tsx?$/;
    const realViolations = output.summary.violations.filter((v) => !SCAFFOLDING.test(v.from));
    expect(realViolations).toHaveLength(0);
  });
});
