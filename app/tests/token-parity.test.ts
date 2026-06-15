// Token-parity test — the fidelity gate. Asserts every value-bearing @theme token
// in `src/styles.css` resolves to its Orc Design Specification §2–4 value (the
// durable SoT — `hifi.css` is a throwaway export and is NEVER imported). Guards
// the hand-port against transcription drift; rendered fidelity is proven later by
// visual-regression (change 3).

import { readFileSync } from "node:fs";
import { fileURLToPath, URL } from "node:url";

import { describe, expect, it } from "vitest";

const css = readFileSync(fileURLToPath(new URL("../src/styles.css", import.meta.url)), "utf8");

/** Pull a single custom-property declaration value out of the stylesheet. */
function tokenValue(name: string): string | undefined {
  const m = css.match(new RegExp(`${name.replace(/[-]/g, "\\-")}\\s*:\\s*([^;]+);`));
  return m ? m[1]!.trim() : undefined;
}

/** Normalize a color to a comparable canonical form (lowercase hex; parsed rgba). */
function color(value: string): string {
  const v = value.trim().toLowerCase();
  const rgba = v.match(/rgba?\(([^)]+)\)/);
  if (rgba) {
    const parts = rgba[1]!.split(",").map((p) => Number(p.trim()));
    return `rgba(${parts.join(",")})`;
  }
  return v;
}

// ── §2 raw palette tier — the literal SoT values. ─────────────────────────────
const PALETTE: Record<string, string> = {
  "--palette-canvas": "#060607",
  "--palette-bg": "#0a0a0b",
  "--palette-raised": "#0d0d0f",
  "--palette-panel": "#0f0f12",
  "--palette-control": "#1a1a1d",
  "--palette-seam-1": "rgba(255,255,255,0.055)",
  "--palette-seam-2": "rgba(255,255,255,0.1)",
  "--palette-seam-3": "rgba(255,255,255,0.16)",
  "--palette-ink-1": "#e8eaed",
  "--palette-ink-2": "#9096a0",
  "--palette-ink-3": "#646a73",
  "--palette-ink-4": "#42474f",
  "--palette-green": "#5bd06b",
  "--palette-green-bright": "#82e592",
  "--palette-amber": "#e0af68",
  "--palette-red": "#ec6a5e",
  "--palette-blue": "#7aa2f7",
};

// ── §3.1 compressed type scale. ───────────────────────────────────────────────
const TYPE_SCALE: Record<string, string> = {
  "--text-eyebrow": "9.5px",
  "--text-meta": "10.5px",
  "--text-ui": "11.5px",
  "--text-card-title": "12px",
  "--text-goal-title": "12.5px",
  "--text-decision": "12.5px",
  "--text-screen-title": "13px",
  "--text-metric": "14px",
};

// ── §4 radii. ─────────────────────────────────────────────────────────────────
const RADII: Record<string, string> = {
  "--radius-control": "6px",
  "--radius-input": "7px",
  "--radius-panel": "8px",
  "--radius-modal": "11px",
};

describe("token parity vs Design Spec §2–4", () => {
  it("raw palette matches the §2 SoT values exactly", () => {
    for (const [name, expected] of Object.entries(PALETTE)) {
      const actual = tokenValue(name);
      expect(actual, `${name} must be declared`).toBeDefined();
      expect(color(actual!), `${name}`).toBe(color(expected));
    }
  });

  it("type scale matches §3.1 (9.5–14px)", () => {
    for (const [name, expected] of Object.entries(TYPE_SCALE)) {
      expect(tokenValue(name), `${name}`).toBe(expected);
    }
    // Terminal/stream text is "~10.5–11px mono".
    const term = Number((tokenValue("--text-term") ?? "").replace("px", ""));
    expect(term).toBeGreaterThanOrEqual(10.5);
    expect(term).toBeLessThanOrEqual(11);
  });

  it("radii match §4 — exactly the four-step ramp (6/7/8/11), no superseded 9px", () => {
    for (const [name, expected] of Object.entries(RADII)) {
      expect(tokenValue(name), `${name}`).toBe(expected);
    }
    // Lock the set: Design Spec §4 defines control 6 · input 7 · card/panel 8 ·
    // modal 11. hifi.css's 9px card radius is superseded (overridden to 8px in the
    // same file), so it is deliberately NOT a token. Guard against drift either way.
    const declared = [...css.matchAll(/--radius-([\w-]+)\s*:/g)].map((m) => m[1]);
    expect(new Set(declared)).toEqual(new Set(["control", "input", "panel", "modal"]));
  });

  it("motion matches §4 (orcblink 1.15s, orcpulse 2.4s, 120ms transitions)", () => {
    expect(tokenValue("--animate-blink")).toMatch(/orcblink\s+1\.15s\s+step-end/);
    expect(tokenValue("--animate-pulse-nub")).toMatch(/orcpulse\s+2\.4s/);
    expect(tokenValue("--default-transition-duration")).toBe("120ms");
    expect(css).toMatch(/@keyframes\s+orcblink/);
    expect(css).toMatch(/@keyframes\s+orcpulse/);
  });

  it("green is published ONLY via the role-doors, aliasing the green palette", () => {
    expect(tokenValue("--color-live")).toBe("var(--palette-green)");
    expect(tokenValue("--color-primary-action")).toBe("var(--palette-green)");
    expect(tokenValue("--color-stream-success")).toBe("var(--palette-green-bright)");
    expect(tokenValue("--color-phase-active")).toBe("var(--palette-green)");
  });

  it("the wrong Phase-0 placeholder tokens do not survive (direct cutover)", () => {
    expect(css).not.toContain("#0b0e14");
    expect(css).not.toContain("#00ff88");
    expect(css).not.toMatch(/--color-accent\s*:/);
    expect(css).not.toMatch(/--color-muted\s*:/);
  });

  it("the semantic role tier is complete for the orchestration surfaces", () => {
    const required = [
      // surfaces / seams / ink
      "surface-canvas", "surface-bg", "surface-raised", "surface-panel", "surface-control",
      "surface-terminal", "seam", "seam-strong", "seam-strongest",
      "ink", "ink-secondary", "ink-tertiary", "ink-quaternary",
      // green role-doors
      "live", "primary-action", "stream-success", "phase-active",
      // RunState (stalled ≠ dead)
      "state-idle", "state-working", "state-awaiting", "state-stalled", "state-dead",
      // AwaitingKind (question ≠ choice, + unknown)
      "await-question", "await-choice", "await-unknown",
      // DomainStatusKind + attention tint
      "status-building", "status-reviewing", "status-question", "status-blocked",
      "status-resolving", "status-pending", "status-paused", "status-done", "attention-tint",
      // ConditionKind severity split
      "cond-needs-you", "cond-fyi", "cond-ack",
      // budget (soft ≠ hard cap)
      "budget-alert", "budget-overcap",
      // cost honesty
      "cost-known", "cost-estimated", "cost-unavailable",
      // focus ring + resilience
      "ring-focus", "seam-reconnect", "shell-degraded",
    ];
    const missing = required.filter((n) => tokenValue(`--color-${n}`) === undefined);
    expect(missing, `missing semantic tokens: ${missing.join(", ")}`).toHaveLength(0);
  });

  it("distinct tokens exist where the flat palette conflates (Stalled≠Dead, soft≠hard budget)", () => {
    expect(tokenValue("--color-state-stalled")).not.toBe(tokenValue("--color-state-dead"));
    expect(tokenValue("--color-await-question")).not.toBe(tokenValue("--color-await-choice"));
    expect(tokenValue("--color-budget-alert")).not.toBe(tokenValue("--color-budget-overcap"));
    // The focus ring is keyboard-first and NOT green (green-discipline).
    expect(tokenValue("--color-ring-focus")).not.toContain("green");
  });
});
