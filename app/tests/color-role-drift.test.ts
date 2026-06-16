// The ColorRole drift gate — the frontend analogue of the wire drift gate.
//
// `styles.css` `@theme` is the token source of truth; `color-roles.generated.ts`
// is generated from it. This test re-parses the stylesheet and asserts the committed
// `COLOR_ROLES` union is byte-for-byte the live `--color-*` role set, so a renamed or
// removed token fails CI (regenerate via `pnpm --filter @orc/app run gen:tokens`)
// rather than silently shipping an unstyled status. It also proves every Domain
// `Treatment` returned by the maps is a real role (token-existence).

import { readFileSync } from "node:fs";
import { fileURLToPath, URL } from "node:url";

import { describe, expect, it } from "vitest";

import { COLOR_ROLES } from "../src/domain/color-roles.generated";
import { ALL_TREATMENTS } from "../src/domain/treatments";

const css = readFileSync(fileURLToPath(new URL("../src/styles.css", import.meta.url)), "utf8");

/** Mirror of `scripts/gen-color-roles.mjs` — the role names declared in `@theme`. */
function parseColorRoles(source: string): string[] {
  const roles = new Set<string>();
  for (const m of source.matchAll(/--color-([\w-]+)\s*:/g)) roles.add(m[1]!);
  return [...roles].sort();
}

describe("ColorRole drift gate", () => {
  it("the committed union matches the live @theme --color-* role set", () => {
    const live = parseColorRoles(css);
    expect([...COLOR_ROLES].sort()).toEqual([...live].sort());
  });

  it("the generated union is the role tier (prefix stripped), never a raw token", () => {
    for (const role of COLOR_ROLES) {
      // A role is a bare semantic name — the `--color-` prefix is stripped, and it
      // resolves to a real declaration in `@theme`.
      expect(role).not.toMatch(/^--/);
      expect(css).toContain(`--color-${role}:`);
    }
  });

  it("every Treatment the Domain maps emit is a real ColorRole (token-existence)", () => {
    const roles = new Set<string>(COLOR_ROLES);
    for (const t of ALL_TREATMENTS) {
      expect(roles, `treatment "${t}" must be a declared --color-* role`).toContain(t);
    }
  });
});
