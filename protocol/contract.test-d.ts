// §4.3 (TypeScript direction) — type-level wire contract test, checked by `tsc --noEmit`.
//
// Proves the "deserialize in TypeScript" direction: sample JSON values (exactly what the Rust side
// serializes) must conform to the generated types, and an exhaustive `switch` over the envelope tag
// has a `never` default — so adding a Rust variant (and regenerating) breaks this until handled.

import type { ClientMessage, ServerMessage } from "./bindings/index";

// Values the daemon sends — must conform to ServerMessage.
const fromDaemon: ServerMessage[] = [
  { type: "CommandResult", data: { id: "c1", outcome: { outcome: "Applied" } } },
  { type: "CommandResult", data: { id: "c2", outcome: { outcome: "Duplicate" } } },
  { type: "QueryResult", data: { id: "q1", kind: { query: "DaemonStatus", version: "0.0.0", agents: 1 } } },
  { type: "Snapshot", data: { project: "p1", topic: { topic: "Fleet" }, seq: 0 } },
  {
    type: "Delta",
    data: {
      project: "p1",
      topic: { topic: "AgentStream", run: "r1" },
      seq: 1,
      event: { event: "AgentOutput", run: "r1", bytes: "hi" },
      caused_by: null,
    },
  },
  // War-Log provenance: a command-rooted Fleet delta echoes its CorrelationId.
  {
    type: "Delta",
    data: {
      project: "p1",
      topic: { topic: "Fleet" },
      seq: 2,
      event: { event: "AgentRespawned", run: "r1" },
      caused_by: "corr-1",
    },
  },
  // A lagged subscriber is told to resync the exact (project, topic) pair.
  { type: "Resync", data: { project: "p1", topic: { topic: "Fleet" }, from: 3 } },
  { type: "Error", data: { error: "Unauthorized" } },
];

// Values a client sends — must conform to ClientMessage. The command union is split by family
// (doubly discriminated: `family` then `command`), so a misrouted family is a type error here too.
const toDaemon: ClientMessage[] = [
  {
    type: "Command",
    data: {
      id: "c1",
      idempotency_key: "k1",
      kind: { family: "AgentControl", command: "Ping", nonce: "n" },
    },
  },
  {
    type: "Command",
    data: {
      id: "c2",
      idempotency_key: "k2",
      kind: {
        family: "AgentControl",
        command: "Approve",
        on: { entity: "Bead", id: "b1" },
        plan_version: null,
      },
    },
  },
  {
    type: "Command",
    data: {
      id: "c3",
      idempotency_key: "k3",
      kind: {
        family: "AgentControl",
        command: "ProvideAnswer",
        on: { entity: "Bead", id: "b1" },
        text: "use postgres",
      },
    },
  },
  {
    type: "Command",
    data: {
      id: "c4",
      idempotency_key: "k4",
      kind: {
        family: "Entity",
        command: "CreateBead",
        project: "p1",
        goal: "g1",
        title: "wire it up",
        description: "wire the seam",
        acceptance_criteria: "it spawns",
      },
    },
  },
  { type: "Query", data: { id: "q1", kind: { query: "DaemonStatus" } } },
  { type: "Subscribe", data: { project: "p1", topic: { topic: "AgentStream", run: "r1" }, from: 7 } },
  { type: "Unsubscribe", data: { project: "p1", topic: { topic: "Fleet" } } },
];

// Exhaustive narrowing with a `never` default — no catch-all arm.
function handle(msg: ServerMessage): string {
  switch (msg.type) {
    case "CommandResult":
      return msg.data.id;
    case "QueryResult":
      return msg.data.id;
    case "Snapshot":
      return String(msg.data.seq);
    case "Delta":
      return String(msg.data.seq);
    case "Resync":
      return String(msg.data.from);
    case "Error":
      return msg.data.error;
    default: {
      const _never: never = msg;
      return _never;
    }
  }
}

// Reference the bindings so unused-symbol lints stay quiet; this file emits nothing.
void fromDaemon;
void toDaemon;
void handle;
