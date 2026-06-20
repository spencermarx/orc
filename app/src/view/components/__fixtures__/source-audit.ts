// A test helper for source-level design-invariant audits — the kind that can't be
// expressed in the type system. Reading source in a test is normally a smell, but
// here it enforces an architectural rule (P5-R10 green-discipline) that a behavioral
// assertion alone can't lock one component deep. Extracted on its second call site
// (Meter.tsx + Text.tsx) per the round-1 review, rather than waiting for a third.
//
// SCOPE GUARDRAIL: this is for type-INVISIBLE *architectural* invariants only (e.g.
// "this file must not import a green token"). Anything observable at runtime belongs
// in an RTL behavior test — do NOT grow this into a general "assert the source says
// X" hammer; that would couple tests to implementation and rot.

import { readFileSync } from "node:fs";
import { join } from "node:path";

import { expect } from "vitest";

/**
 * Assert that `relPath` (relative to the app root) neither IMPORTS nor CALLS any of
 * `names`. A prose comment MAY still mention the symbol (to explain why it's
 * forbidden) — only real imports/calls fail.
 *
 * Regex, not AST — named imports (`import { name }`) + bare calls (`name(`) only. It
 * does NOT detect `import * as ns` or `obj.name()` method calls. Sufficient for the
 * current `treatmentToTone` audits; harden (or move to an AST walk) if a third call
 * site needs a shape this misses.
 */
export function expectFileImportsNoneOf(relPath: string, names: readonly string[]): void {
  const src = readFileSync(join(process.cwd(), relPath), "utf8");
  for (const name of names) {
    expect(src, `${relPath} must not import ${name}`).not.toMatch(
      new RegExp(`import\\s*\\{[^}]*\\b${name}\\b`),
    );
    expect(src, `${relPath} must not call ${name}`).not.toMatch(new RegExp(`\\b${name}\\s*\\(`));
  }
}
