// The Fantastical relabel map — the gateway side of the chrome-noun indirection.
// Keyed by the closed `ChromeTerm` union (so a machine-truth string can't enter),
// valued by branded `ChromeLabel`s. Standard labels now; the full Fantastical
// strings (and the light theme) are Phase 8 — this is the seam, not the content.

import { chromeLabel, type ChromeLabel, type ChromeTerm } from "../domain";

export const CHROME_LABELS: Record<ChromeTerm, ChromeLabel> = {
  Workspace: chromeLabel("Workspace"),
  Project: chromeLabel("Project"),
  Goal: chromeLabel("Goal"),
  Bead: chromeLabel("Bead"),
  Inbox: chromeLabel("Inbox"),
};

/** Resolve a chrome noun to its display label (a machine-truth string can't be passed here). */
export function relabel(term: ChromeTerm): ChromeLabel {
  return CHROME_LABELS[term];
}
