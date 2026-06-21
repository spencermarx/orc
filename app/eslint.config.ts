// ESLint flat config (TypeScript) — the lint-tier of the anti-slop constitution
// (frontend-architecture-enforcement) plus the table-stakes React baseline.
// Loaded via ESLint's native TS-config support (jiti).
//
// Gates that FAIL CI (run with --max-warnings=0):
//   • anti-slop/*          — no-raw-color, green-discipline, no-glow,
//                            no-oversized-type, no-mono-everything, no-emoji
//   • react-hooks/*        — rules-of-hooks + exhaustive-deps (load-bearing for
//                            the view/hooks separation)
//   • jsx-a11y/*           — lint-tier accessibility (axe/RTL is change 3)
//   • @typescript-eslint/* — the recommended TS baseline

import js from "@eslint/js";
import tseslint from "typescript-eslint";
import reactHooks from "eslint-plugin-react-hooks";
import jsxA11y from "eslint-plugin-jsx-a11y";
import globals from "globals";

import antiSlop from "./eslint-rules/anti-slop";

export default tseslint.config(
  {
    ignores: [
      "dist/**",
      "storybook-static/**",
      "node_modules/**",
      "coverage/**",
      "**/__fixtures__/**",
    ],
  },

  js.configs.recommended,
  ...tseslint.configs.recommended,

  // Tooling / config files run on Node (dependency-cruiser config, build scripts).
  {
    files: ["**/*.{js,cjs,mjs}"],
    languageOptions: { globals: { ...globals.node } },
  },
  {
    files: ["**/*.cjs"],
    languageOptions: { sourceType: "commonjs" },
  },

  // TypeScript baseline tweaks (the project compiles under strict tsc).
  {
    files: ["**/*.{ts,tsx}"],
    languageOptions: {
      globals: { ...globals.browser },
    },
    rules: {
      // TS already enforces symbol resolution.
      "no-undef": "off",
      "@typescript-eslint/no-unused-vars": [
        "error",
        { argsIgnorePattern: "^_", varsIgnorePattern: "^_", caughtErrorsIgnorePattern: "^_" },
      ],
    },
  },

  // The lint-tier anti-slop rules — scoped to product source (not tooling).
  {
    files: ["src/**/*.{ts,tsx}"],
    plugins: { "anti-slop": antiSlop },
    rules: {
      "anti-slop/no-raw-color": "error",
      "anti-slop/green-discipline": "error",
      "anti-slop/no-glow": "error",
      "anti-slop/no-oversized-type": "error",
      "anti-slop/no-mono-everything": "error",
      "anti-slop/no-emoji": "error",
    },
  },

  // §28 made structural (SF-3): no client-derived `RunState::Stalled` rollup. Scoped to
  // the PRODUCTION derivation layers (`domain/`+`hooks/`); the `view/` molecule rendering
  // a single run's state is legitimate (out of scope), and tests are excluded so the §28
  // runtime gate may still assert the ABSENCE of a "stalled" rollup (`… !== "Stalled"`).
  {
    files: ["src/domain/**/*.{ts,tsx}", "src/hooks/**/*.{ts,tsx}"],
    ignores: ["**/*.test.{ts,tsx}", "**/__fixtures__/**"],
    plugins: { "anti-slop": antiSlop },
    rules: { "anti-slop/no-runstate-rollup": "error" },
  },

  // The allowlisted-path override the anti-slop register reserved: `font-mono` is
  // machine-truth only, and these primitives ARE the machine-truth renderers —
  // streamed terminal output (`TerminalStream`), cost/metric figures (`MetricCell`),
  // the ⌘K kbd hint (`CommandTrigger`), and — added by the Phase-5 control primitives
  // (change 1) — the spend/cap cost figures (`Meter`/`MoneyInput`), the numeric
  // threshold readout (`Slider`), and the goal-id fixtures the `Table` story renders.
  // Phase-5 change (2) adds the Project §13 surface renderers — the goal branch / id /
  // cost / age footer (`GoalCard`), the mono activity feed (`ActivityFeed`), the cost-
  // rollup figure (`CostRollupPill`), the goal-id/cost history rows (`GoalHistoryTable`),
  // and the header's mono repo-path subline (`RepoPathSubline` — its own molecule, so the
  // route file itself stays mono-free per S-12).
  // Mono stays forbidden everywhere else (no "mono everything").
  {
    files: [
      "src/view/components/Text.tsx",
      "src/view/components/TerminalStream.tsx",
      "src/view/components/MetricCell.tsx",
      "src/view/components/CommandTrigger.tsx",
      "src/view/components/TurnEntry.tsx",
      "src/view/components/Composer.tsx",
      "src/view/components/Meter.tsx",
      "src/view/components/MoneyInput.tsx",
      "src/view/components/Slider.tsx",
      "src/view/components/Table.stories.tsx",
      "src/view/components/GoalCard.tsx",
      "src/view/components/ActivityFeed.tsx",
      "src/view/components/CostRollupPill.tsx",
      "src/view/components/GoalHistoryTable.tsx",
      "src/view/components/RepoPathSubline.tsx",
    ],
    rules: { "anti-slop/no-mono-everything": "off" },
  },

  // React baseline — rules-of-hooks + exhaustive-deps as errors.
  {
    files: ["src/**/*.{ts,tsx}"],
    plugins: { "react-hooks": reactHooks },
    rules: {
      "react-hooks/rules-of-hooks": "error",
      "react-hooks/exhaustive-deps": "error",
    },
  },

  // Lint-tier accessibility on the rendered surfaces.
  {
    ...jsxA11y.flatConfigs.recommended,
    files: ["src/**/*.tsx"],
  },
);
