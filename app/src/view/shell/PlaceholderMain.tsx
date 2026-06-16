// `PlaceholderMain` — the route-main skeleton every node renders in 4a. The Phase-5
// operator screens (Hub / Inbox / Project / Goal / Session) slot into this same main
// region; here each is a labelled placeholder that echoes the node title + its
// machine-truth id, so navigation/deep-linking is provable with zero live data.
// Props-only; the route component supplies the title + id from the route params.

import { cn } from "../cn";
import { Surface } from "../components/Surface";
import { Text } from "../components/Text";

export type PlaceholderMainProps = {
  /** The node noun (e.g. "Project") — the screen that fills this region in Phase 5. */
  title: string;
  /** The machine-truth id of the current node, if any (mono). */
  id?: string | null;
  /** A one-line description of the eventual screen. */
  detail: string;
  /** A stable test id for the e2e / RTL deep-link assertions. */
  testid?: string;
  className?: string;
};

export function PlaceholderMain({ title, id, detail, testid, className }: PlaceholderMainProps) {
  return (
    <section data-testid={testid} className={cn("h-full", className)}>
      <Surface
        elevation="panel"
        seam="hairline"
        className="flex h-full flex-col gap-2 rounded-panel p-6"
      >
        <div className="flex items-baseline gap-2">
          <Text variant="screenTitle" as="h1">
            {title}
          </Text>
          {id != null && id !== "" && (
            <Text variant="term" treatment="ink-secondary">
              {id}
            </Text>
          )}
        </div>
        <Text variant="meta" as="p" treatment="ink-tertiary">
          {detail}
        </Text>
        <Text variant="eyebrow" treatment="ink-quaternary">
          Phase 5
        </Text>
      </Surface>
    </section>
  );
}
