// `RepoPathSubline` — the project header's mono repo-path subline. A filesystem path is
// machine-truth, so it renders in `font-mono`; isolating it in its own molecule keeps the
// `no-mono-everything` allow-list scoped to THIS cell rather than the whole route file
// (S-12 — the route main houses mixed responsibilities, so it should not be free to use
// `font-mono` for non-machine-truth content).

import { cn } from "../cn";
import { Text } from "./Text";

export type RepoPathSublineProps = {
  readonly path: string;
  readonly className?: string;
};

export function RepoPathSubline({ path, className }: RepoPathSublineProps) {
  return (
    <Text variant="meta" truncate className={cn("font-mono", className)}>
      {path}
    </Text>
  );
}
