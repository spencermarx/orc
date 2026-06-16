// Composition root for the R10 scripted browser lane (the 3b transport+render leg) —
// a thin test-harness like the walking-skeleton `App`, NOT a shipped layer. It wires
// ONE live bead-card over the real gateway + hooks: launch a `fake-agent`, find its
// run, subscribe its AgentStream, and render `<BeadCard {...useBeadCard(run)}/>`. The
// Playwright spec drives it against the real daemon + `fake-agent` (real ANSI) and
// asserts the mini-terminal renders parsed lines, the cursor blinks, and a forced
// reconnect surfaces the honest seam. The connected wiring proper is Phase-5.

import { useEffect, useMemo } from "react";

import type { RunId } from "@orc/protocol";
import { Gateway, daemonUrlFromLocation } from "./gateway";
import { GatewayProvider, useBeadCard, useConnection, useGateway, useProjection, useTopic } from "./hooks";
import { BeadCard } from "./view";

const SYSTEM_PROJECT = "proj-system";

// A stable selector — the first known run (the launched fake-agent), or null.
const selectFirstRun = (s: { runs: Readonly<Record<string, unknown>> }): RunId | null =>
  (Object.keys(s.runs)[0] as RunId | undefined) ?? null;

export function BeadCardLane() {
  const gateway = useMemo(() => new Gateway(daemonUrlFromLocation(window.location.search)), []);
  return (
    <GatewayProvider gateway={gateway}>
      <BeadCardLaneInner />
    </GatewayProvider>
  );
}

function BeadCardLaneInner() {
  const gateway = useGateway();
  const status = useConnection();
  const run = useProjection(selectFirstRun);

  useEffect(() => {
    gateway.connect();
    const unsubscribe = gateway.subscribeTopic(SYSTEM_PROJECT, { topic: "Fleet" });
    gateway.sendCommand({
      id: "bead-lane-launch",
      idempotency_key: "bead-lane-launch",
      kind: {
        family: "AgentControl",
        command: "Launch",
        harness: "Fake",
        role: "Engineer",
        inhabits: { entity: "Project", id: SYSTEM_PROJECT },
        label: "bead-lane",
        persona: { persona: "Role", value: "Engineer" },
        kickoff: null,
      },
    });
    return () => {
      unsubscribe();
      gateway.disconnect();
    };
  }, [gateway]);

  return (
    <main className="min-h-screen p-6">
      <header className="mb-4 flex items-center gap-3">
        <h1 className="text-ui tracking-wide text-ink">orc · bead-card lane</h1>
        <span data-testid="status" className="text-meta text-ink-tertiary">
          {status.toLowerCase()}
        </span>
      </header>
      <div className="w-[28rem]" data-testid="bead-card">
        {run === null ? (
          <p className="text-meta text-ink-tertiary">waiting for a run…</p>
        ) : (
          <LiveBeadCard run={run} />
        )}
      </div>
    </main>
  );
}

/** Subscribe the run's AgentStream and render its live bead-card view-model. */
function LiveBeadCard({ run }: { run: RunId }) {
  useTopic(SYSTEM_PROJECT, { topic: "AgentStream", run });
  const vm = useBeadCard(run);
  return <BeadCard {...vm} />;
}
