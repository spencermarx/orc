// `ChromeLabel` (a branded display string) + the closed `ChromeTerm` union (the
// relabelable chrome nouns). The Fantastical indirection only ever remaps these
// nouns — machine-truth strings (ids/paths/statuses/branches) are not `ChromeTerm`,
// so they are **structurally incapable** of entering the relabel map (a compile
// error). The relabel MAP itself lives in the gateway (presentation), keyed by
// `ChromeTerm` → `ChromeLabel`.

declare const chromeLabelBrand: unique symbol;

/** A display label for a chrome noun — branded so a raw string can't masquerade as one. */
export type ChromeLabel = string & { readonly [chromeLabelBrand]: "ChromeLabel" };

/** The closed set of relabelable chrome nouns. Machine-truth strings are excluded by construction. */
export type ChromeTerm = "Workspace" | "Project" | "Goal" | "Bead" | "Inbox";

/** The sole constructor for a `ChromeLabel` (the relabel map uses it). */
export function chromeLabel(label: string): ChromeLabel {
  return label as ChromeLabel;
}
