// A presentational component: a pure function of props, no logic, no fetching. The walking
// skeleton's single streamed pane (the only product surface in Phase 0).

import type { ConnectionStatus } from "./ws-client";

type Props = {
  status: ConnectionStatus;
  pingOutcome: string | null;
  output: string;
};

const STATUS_DOT: Record<ConnectionStatus, string> = {
  connecting: "text-muted",
  connected: "text-accent",
  closed: "text-red-400",
};

export function StreamedPane({ status, pingOutcome, output }: Props) {
  return (
    <main className="min-h-screen p-6 flex flex-col gap-4">
      <header className="flex items-center gap-3">
        <span className={`text-lg ${STATUS_DOT[status]}`} aria-hidden>
          ●
        </span>
        <h1 className="text-sm tracking-wide text-ink">orc · walking skeleton</h1>
        <span data-testid="status" className="text-xs text-muted">
          {status}
        </span>
      </header>

      <dl className="text-xs text-muted flex gap-6">
        <div className="flex gap-2">
          <dt>command</dt>
          <dd data-testid="ping" className="text-ink">
            {pingOutcome ?? "—"}
          </dd>
        </div>
      </dl>

      <section
        className="flex-1 rounded-md bg-surface p-4 overflow-auto whitespace-pre-wrap text-ink text-xs"
        data-testid="output"
        aria-label="agent output"
      >
        {output || "waiting for agent…"}
      </section>
    </main>
  );
}
