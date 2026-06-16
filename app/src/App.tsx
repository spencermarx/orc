// Composition: drives the walking-skeleton flow over the real gateway. A minimal
// `useSyncExternalStore` adapter binds the gateway's framework-agnostic observable
// to React (the same bridge the change-3b `hooks/` layer generalizes — TanStack/
// Zustand were cut, see ADR-019); this throwaway view is replaced by the real shell
// in change 4. The e2e selectors are preserved — it now proves the real transport,
// not the deleted Phase-0 `ws-client`.

import { useEffect, useMemo, useSyncExternalStore } from "react";

import { Gateway, daemonUrlFromLocation } from "./gateway";
import { StreamedPane } from "./StreamedPane";

// A fleet/un-orchestrated run inhabits the reserved system project (Phase 2 binds
// run→entity at spawn; orchestrated runs inhabit a bead/goal).
const SYSTEM_PROJECT = "proj-system";

export function App() {
  const gateway = useMemo(() => new Gateway(daemonUrlFromLocation(window.location.search)), []);

  useEffect(() => {
    gateway.connect();
    // Subscriptions are per-(project, topic): the fleet stream is scoped to the system project.
    const unsubscribe = gateway.subscribeTopic(SYSTEM_PROJECT, { topic: "Fleet" });
    gateway.sendCommand({
      id: "ui-ping",
      idempotency_key: "ui-ping",
      kind: { family: "AgentControl", command: "Ping", nonce: "hello" },
    });
    gateway.sendCommand({
      id: "ui-launch",
      idempotency_key: "ui-launch",
      kind: {
        family: "AgentControl",
        command: "Launch",
        harness: "Fake",
        role: "Engineer",
        inhabits: { entity: "Project", id: SYSTEM_PROJECT },
        label: "ui",
        persona: { persona: "Role", value: "Engineer" },
        kickoff: null,
      },
    });
    return () => {
      unsubscribe();
      gateway.disconnect();
    };
  }, [gateway]);

  const snapshot = useSyncExternalStore(gateway.subscribe, gateway.getSnapshot);
  const output = Object.values(snapshot.streams)
    .flatMap((ring) => ring.chunks)
    .join("");
  const pingOutcome = snapshot.commandResults["ui-ping"]?.outcome ?? null;

  return <StreamedPane status={snapshot.connection} pingOutcome={pingOutcome} output={output} />;
}
