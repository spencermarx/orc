/**
 * Four-layer architecture boundaries (frontend-architecture-enforcement).
 *
 *   view ── (types only) ──▶ domain ◀── hooks ──▶ gateway ──▶ @orc/protocol
 *
 * Coarse, stable boundaries — independent of the layers' internal shape — so
 * changes (2)–(3) populate the layers without re-authoring these rules. Made
 * non-vacuous TODAY by the negative-fixture test (`tests/layer-boundaries.test.ts`),
 * which runs this exact ruleset against intentionally-illegal fixtures and asserts
 * the gate fires. The CLI gate (`depcruise src`) excludes `__fixtures__` so those
 * deliberate violations don't fail the everyday lane.
 */
// NB: dependency-cruiser matches `to.path` against the RESOLVED file path, so
// npm packages are matched by their `/node_modules/<pkg>/` segment (stable across
// pnpm's `.pnpm/<pkg>@<ver>/node_modules/<pkg>/` layout), and the `@orc/protocol`
// workspace package by its real `protocol/{index,bindings}` path. `@tanstack/*`
// is matched as `(^|/)@tanstack/` so the rule fires on the bare specifier too —
// i.e. it forbids the import even before TanStack is installed (it isn't yet).
const forbidden = [
  {
    name: "no-react-in-domain",
    comment: "domain/** is headless pure-TS — no React.",
    severity: "error",
    from: { path: "^src/domain" },
    to: { path: "/node_modules/(react|react-dom)/" },
  },
  {
    name: "no-tanstack-in-domain",
    comment: "domain/** is headless pure-TS — no TanStack.",
    severity: "error",
    from: { path: "^src/domain" },
    to: { path: "(^|/)@tanstack/" },
  },
  {
    name: "no-gateway-in-domain",
    comment: "domain/** must not depend on the gateway (one-way: gateway → domain).",
    severity: "error",
    from: { path: "^src/domain" },
    to: { path: "^src/gateway" },
  },
  {
    name: "no-gateway-in-view",
    comment: "view/** never touches the gateway — data arrives via hooks/.",
    severity: "error",
    from: { path: "^src/view" },
    to: { path: "^src/gateway" },
  },
  {
    name: "no-tanstack-in-view",
    comment: "view/** is presentational — no TanStack (router lives at the composition root).",
    severity: "error",
    from: { path: "^src/view" },
    to: { path: "(^|/)@tanstack/" },
  },
  {
    name: "no-hooks-in-view",
    comment:
      "view/** is props-only chrome — it never calls hooks/ (the composition root resolves hooks into props).",
    severity: "error",
    from: { path: "^src/view" },
    to: { path: "^src/hooks" },
  },
  {
    name: "no-tanstack-in-hooks",
    comment:
      "hooks/** is the gateway-bridge layer — no TanStack (the router is used only at the shell/route composition root).",
    severity: "error",
    from: { path: "^src/hooks" },
    to: { path: "(^|/)@tanstack/" },
  },
  {
    name: "no-tanstack-query-anywhere",
    comment: "TanStack *Query* is cut (ADR-019) — only TanStack *Router* is permitted.",
    severity: "error",
    from: { path: "^src/" },
    to: { path: "(^|/)@tanstack/(react-)?query" },
  },
  {
    name: "no-zustand-anywhere",
    comment: "Zustand is cut (ADR-019) — the gateway + the tiny shell store are the only stores.",
    severity: "error",
    from: { path: "^src/" },
    // Match the bare specifier too (so the gate is real even though zustand isn't installed).
    to: { path: "(^|/)zustand($|/)" },
  },
  {
    name: "view-imports-domain-types-only",
    comment: "view/** may import domain *types* only — never domain logic (values).",
    severity: "error",
    from: { path: "^src/view" },
    to: { path: "^src/domain", dependencyTypesNot: ["type-only"] },
  },
  {
    name: "gateway-sole-protocol-value-importer",
    // Dormant-but-correct: the `@orc/protocol` barrel is `export type *`, so there
    // are no values to import — change (2) folds Snapshot+Delta using protocol
    // *types* only (no value is manufactured to light this rule). It stays armed so
    // that if a protocol value export ever appears, only the gateway may import it.
    // Proven live now via tests/layer-boundaries.test.ts (namespace-value fixture).
    comment:
      "@orc/protocol *values* may only be imported by gateway/** (type-only imports are allowed anywhere).",
    severity: "error",
    from: { path: "^src/", pathNot: "^src/gateway" },
    to: {
      path: "(node_modules/@orc/protocol|/protocol/(index\\.ts|bindings/))",
      dependencyTypesNot: ["type-only"],
    },
  },
];

/** @type {import('dependency-cruiser').IConfiguration} */
module.exports = {
  forbidden,
  options: {
    doNotFollow: { path: "node_modules" },
    // The everyday CLI lane skips the deliberate fixtures + dev/test scaffolding;
    // the test runs the ruleset against the fixtures directly to prove the gate is
    // live. `*.stories.tsx` is excluded alongside `__fixtures__`/tests: a Storybook
    // story is dev scaffolding that MAY call domain *values* (`statusToChip`,
    // `railNodeStates`, `costFigureLabel`) to build realistic fixtures, while the
    // shipped components stay type-only — without this exclude the view-boundary
    // (`view ⊀ domain-values`) and the Storybook gates are mutually unsatisfiable.
    exclude: { path: "(/__fixtures__/|\\.stories\\.tsx$|\\.test\\.tsx?$)" },
    tsPreCompilationDeps: true,
    tsConfig: { fileName: "tsconfig.json" },
    enhancedResolveOptions: {
      exportsFields: ["exports"],
      conditionNames: ["import", "require", "node", "default", "types"],
      extensions: [".ts", ".tsx", ".js", ".jsx"],
    },
  },
};
