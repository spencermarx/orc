/**
 * Local ESLint plugin — the lint-tier anti-slop rules made mechanical
 * (frontend-architecture-enforcement). Each rule inspects string and template
 * literals (and JSX text, for glyphs) and fails CI on a violation, so the wrong
 * thing does not merely get discouraged — it does not pass the gate.
 *
 * Color/type/icon tokens live ONLY in `styles.css` (`@theme`), which ESLint does
 * not lint, so any color/green/oversized-type/emoji literal appearing in TS/TSX
 * is by definition a raw value outside the token system — exactly what these
 * rules forbid. Components must reference the semantic `--color-*` / `--text-*`
 * utilities instead.
 *
 * Authored in TypeScript (strong typing always) and loaded by `eslint.config.ts`
 * via ESLint's native TS-config support (jiti).
 */

import type { ESLint, Rule } from "eslint";

type StringCheck = (value: string, node: Rule.Node) => void;

/** Walk every string-bearing literal / JSX-text node, calling `check(value, node)`. */
function stringVisitor(check: StringCheck): Rule.RuleListener {
  const visit = (value: string | null | undefined, node: Rule.Node): void => {
    if (value != null) check(value, node);
  };
  return {
    Literal(node) {
      if (typeof node.value === "string") visit(node.value, node);
    },
    TemplateElement(node) {
      visit(node.value.cooked ?? node.value.raw, node);
    },
    // JSX text is not an ESTree node, but ESLint still dispatches the selector;
    // narrow it locally (the cast is confined to this one boundary).
    JSXText(node: Rule.Node & { value: string }) {
      visit(node.value, node);
    },
  } as Rule.RuleListener;
}

interface PatternRuleSpec {
  description: string;
  pattern: RegExp;
  message: string;
}

/** A rule that reports when any matched string contains `pattern`. */
function patternRule({ description, pattern, message }: PatternRuleSpec): Rule.RuleModule {
  return {
    meta: { type: "problem", docs: { description }, schema: [] },
    create(context) {
      return stringVisitor((value, node) => {
        // Fresh lastIndex each call (patterns may be global for emoji scanning).
        pattern.lastIndex = 0;
        if (pattern.test(value)) context.report({ node, message });
      });
    },
  };
}

// Hex / rgb / hsl color literals, arbitrary Tailwind color utilities, AND any
// raw-tier `--palette-*` reference. Components reference ONLY the semantic tier
// (`--color-*` utilities); the raw palette generates no utilities, so this also
// catches the one remaining leak path — a `var(--palette-…)` in an inline style.
const RAW_COLOR =
  /#(?:[0-9a-fA-F]{3,4}){1,2}\b|(?:rgb|hsl)a?\([^)]*\)|\b(?:bg|text|border|ring|ring-offset|fill|stroke|from|via|to|decoration|outline|caret|accent|divide|placeholder|shadow)-\[#|--palette-/;

// Any green color reference (hex / rgb / Tailwind `*-green` utility). Green is
// reachable only via the role-door token utilities (`bg-live`, `text-primary-action`,
// `text-stream-success`, `text-phase-active`), none of which contain "green".
const GREEN =
  /#5bd06b\b|#82e592\b|(?:rgb|hsl)a?\(\s*91\s*,\s*208\s*,\s*107|\b(?:bg|text|border|ring|fill|stroke|from|via|to|outline|decoration)-green(?:-\d{2,3})?\b/i;

// Glow shadows — every `shadow-*` except the allowlisted halo/overlay token set
// (`shadow-overlay`, `shadow-halo`) and `shadow-none`.
const GLOW = /\bshadow-(?:sm|md|lg|xl|2xl|inner|\[)/;

// Oversized / off-scale font-size utilities — only the `@theme` `--text-*` steps
// are allowed. Bans default Tailwind size keywords and arbitrary `text-[..px]`.
// The `(?![-\w])` lookahead lets through our token utilities (`text-screen-title`,
// `text-ui`, …) since those have a `-`/word char after the keyword stem.
const OVERSIZED_TYPE =
  /\btext-(?:xs|sm|base|lg|xl|[2-9]xl)(?![-\w])|\btext-\[[^\]]*(?:px|rem|em|%)\]/;

// `font-mono` outside an allowlisted machine-truth path (none yet — the path
// allowlist arrives with the change-3 components via a scoped override).
const MONO = /\bfont-mono\b/;

// Emoji + decorative unicode-glyph icon substitutes (Design Spec §4 — icons are
// Lucide line icons). The in-terminal semantic glyphs ($ › ✓ ! ⚠ ✕) are NOT
// matched here; they arrive with the terminal primitive (change 3) under a scoped
// allowance. The skeleton's `●` is removed by this change.
const EMOJI = /[\u{1F000}-\u{1FAFF}\u{2600}-\u{27BF}\u{2190}-\u{21FF}\u{25A0}-\u{25FF}•●○◆❖]/u;

const rules: Record<string, Rule.RuleModule> = {
  "no-raw-color": patternRule({
    description:
      "Color comes only from the semantic --color-* tier (no hex/rgb/hsl, no arbitrary color utility, no raw --palette-* token).",
    pattern: RAW_COLOR,
    message:
      "Raw color / raw-tier token is forbidden — reference the semantic tier (e.g. text-ink, bg-surface-panel), never a hex/rgb/hsl literal, an arbitrary color utility, or a raw --palette-* token.",
  }),
  "green-discipline": patternRule({
    description:
      "Green is reachable only via the four role-door tokens (live/primary-action/stream-success/phase-active).",
    pattern: GREEN,
    message:
      "Green is reserved — use a role-door utility (bg-live, text-primary-action, text-stream-success, text-phase-active). Green must never mark 'needs you' or decoration.",
  }),
  "no-glow": patternRule({
    description:
      "No glow shadows — panels separate by elevation + seam; shadows only for true overlays.",
    pattern: GLOW,
    message:
      "Glow shadow is forbidden — separate surfaces by elevation + a hairline seam (the elevation cva). Drop shadows are reserved for true overlays (change 3).",
  }),
  "no-oversized-type": patternRule({
    description:
      "Type sizes come only from the @theme --text-* scale (no off-scale/arbitrary font sizes).",
    pattern: OVERSIZED_TYPE,
    message:
      "Off-scale font size is forbidden — use a --text-* step (e.g. text-screen-title, text-ui). Hierarchy comes from weight + color, not size.",
  }),
  "no-mono-everything": patternRule({
    description: "Mono is machine-truth only — font-mono is restricted to allowlisted paths.",
    pattern: MONO,
    message:
      "font-mono is restricted to machine-truth (branches, paths, ids, cost, streamed output). The allowlisted-path override arrives with the change-3 components.",
  }),
  "no-emoji": patternRule({
    description: "No emoji / unicode-glyph icon substitutes — icons are Lucide line icons.",
    pattern: EMOJI,
    message:
      "Emoji / unicode-glyph icons are forbidden — use a Lucide icon (lucide-react). The skeleton's ● glyph must be replaced.",
  }),
  // §28 made structural (SF-3): "Stalled is orchestrator-owned, never a client-derived
  // rollup." This flags the rollup SHAPE — a `"Stalled"` literal inside an aggregating
  // member call (`filter`/`reduce`/`some`/`every`/`count`/`map`/`flatMap`) — wherever it
  // is wired (the config scopes this rule to `domain/**`+`hooks/**`; the `view/` molecule
  // rendering a single run's `RunState` is legitimate and out of scope). A bare object
  // KEY `Stalled` (the `runStateToTreatment` map) is untouched — it is not inside an
  // aggregate call. The asymmetry the review named (a compile-pin for the wire surface,
  // a single runtime smoke for §28) is closed: a future `RunState::Stalled` rollup helper
  // fails the lint gate the moment it is authored, not only if it reaches the bento.
  "no-runstate-rollup": {
    meta: {
      type: "problem",
      docs: { description: "No client-derived RunState::Stalled rollup (§28) — server-owned only." },
      schema: [],
    },
    create(context) {
      const AGGREGATORS = new Set([
        "filter",
        "reduce",
        "reduceRight",
        "some",
        "every",
        "count",
        "map",
        "flatMap",
      ]);
      const hasStalled = (node: unknown, seen = new Set<unknown>()): boolean => {
        if (node === null || typeof node !== "object") return false;
        if (seen.has(node)) return false;
        seen.add(node);
        if (Array.isArray(node)) return node.some((n) => hasStalled(n, seen));
        const record = node as Record<string, unknown> & { type?: string; value?: unknown };
        if (record.type === "Literal" && record.value === "Stalled") return true;
        for (const key of Object.keys(record)) {
          if (key === "parent") continue;
          if (hasStalled(record[key], seen)) return true;
        }
        return false;
      };
      return {
        CallExpression(node) {
          const callee = node.callee;
          if (callee.type !== "MemberExpression" || callee.property.type !== "Identifier") return;
          if (!AGGREGATORS.has(callee.property.name)) return;
          if (node.arguments.some((arg) => hasStalled(arg))) {
            context.report({
              node,
              message:
                "§28: no client-derived `RunState::Stalled` rollup — a `Stalled` literal inside an aggregating call (filter/reduce/some/every/count/map) in domain/hooks is the orchestrator-owned cross-project signal (Hub, server-owned, BF-8). Render run state at its native altitude; never sum it into a project/workspace count.",
            });
          }
        },
      };
    },
  },
};

const plugin: ESLint.Plugin = { rules };
export default plugin;
