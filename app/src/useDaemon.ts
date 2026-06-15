// The hook layer: bridges the WS gateway to React state and drives the walking-skeleton flow
// (subscribe → idempotent ping → launch an agent → render its streamed output). No rendering
// here; no raw wire shapes above the gateway.

import { useEffect, useState } from "react";

import type { ServerMessage } from "@orc/protocol";

import { DaemonClient, type ConnectionStatus } from "./ws-client";

export type DaemonView = {
  status: ConnectionStatus;
  pingOutcome: string | null;
  output: string;
};

export function useDaemon(url: string): DaemonView {
  const [status, setStatus] = useState<ConnectionStatus>("connecting");
  const [pingOutcome, setPingOutcome] = useState<string | null>(null);
  const [output, setOutput] = useState<string>("");

  useEffect(() => {
    const client = new DaemonClient(url);

    client.onOpen(() => {
      setStatus("connected");
      // Subscriptions are per-(project, topic): the fleet stream is scoped to the reserved system
      // project (orchestrated projects each subscribe to their own scope).
      client.send({
        type: "Subscribe",
        data: { project: "proj-system", topic: { topic: "Fleet" }, from: null },
      });
      client.send({
        type: "Command",
        data: {
          id: "ui-ping",
          idempotency_key: "ui-ping",
          kind: { family: "AgentControl", command: "Ping", nonce: "hello" },
        },
      });
      client.send({
        type: "Command",
        data: {
          id: "ui-launch",
          idempotency_key: "ui-launch",
          kind: {
            family: "AgentControl",
            command: "Launch",
            harness: "Fake",
            role: "Engineer",
            // A fleet/un-orchestrated run inhabits the reserved system project (Phase 2 binds the
            // run→entity at spawn; orchestrated runs inhabit a bead/goal).
            inhabits: { entity: "Project", id: "proj-system" },
            label: "ui",
            persona: { persona: "Role", value: "Engineer" },
            // A UI-launched fleet run is briefed interactively, not via a kickoff.
            kickoff: null,
          },
        },
      });
    });

    client.onMessage((msg: ServerMessage) => {
      switch (msg.type) {
        case "CommandResult":
          setPingOutcome(msg.data.outcome.outcome);
          break;
        case "Delta":
          if (msg.data.event.event === "AgentOutput") {
            setOutput(msg.data.event.chunk);
          }
          break;
        case "Snapshot":
        case "QueryResult":
        case "Resync":
        case "Error":
          // Resync handling (re-subscribe Fleet from `from`; surface an AgentStream seam) is the
          // Phase-4 gateway's concern; the walking-skeleton view ignores it.
          break;
        default: {
          const _never: never = msg;
          return _never;
        }
      }
    });

    client.onClose(() => setStatus("closed"));

    return () => client.close();
  }, [url]);

  return { status, pingOutcome, output };
}
