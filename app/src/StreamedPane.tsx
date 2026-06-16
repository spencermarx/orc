// A presentational component: a pure function of props, no logic, no fetching. The
// walking skeleton's single streamed pane. Styled with the semantic `--color-*` /
// `--text-*` / `--radius-*` token utilities only. Replaced wholesale in change 4;
// the `data-testid` selectors the e2e depends on are preserved.

import { Circle } from "lucide-react";

import type { ConnectionStatus } from "./gateway";

type Props = {
  status: ConnectionStatus;
  pingOutcome: string | null;
  output: string;
};

// `Connected` is a genuine live signal → the green `--color-live` role-door; the
// degraded/reconnect states bind the R9 resilience tokens reserved in change 1.
const STATUS_DOT: Record<ConnectionStatus, string> = {
  Connecting: "text-ink-tertiary",
  Connected: "text-live",
  Reconnecting: "text-seam-reconnect",
  Disconnected: "text-shell-degraded",
};

export function StreamedPane({ status, pingOutcome, output }: Props) {
  return (
    <main className="min-h-screen p-6 flex flex-col gap-4">
      <header className="flex items-center gap-3">
        <Circle className={`size-2.5 ${STATUS_DOT[status]}`} fill="currentColor" aria-hidden />
        <h1 className="text-ui tracking-wide text-ink">orc · walking skeleton</h1>
        <span data-testid="status" className="text-meta text-ink-tertiary">
          {status.toLowerCase()}
        </span>
      </header>

      <dl className="text-meta text-ink-tertiary flex gap-6">
        <div className="flex gap-2">
          <dt>command</dt>
          <dd data-testid="ping" className="text-ink">
            {pingOutcome ?? "—"}
          </dd>
        </div>
      </dl>

      <section
        className="flex-1 rounded-panel bg-surface-panel p-4 overflow-auto whitespace-pre-wrap text-ink text-meta"
        data-testid="output"
        aria-label="agent output"
      >
        {output || "waiting for agent…"}
      </section>
    </main>
  );
}
