// `useTopic` — a mount-scoped subscription to a `(project, topic)` pair over the
// gateway's ref-counted `subscribeTopic`. The ref-count is gateway-owned, so React 19
// Strict-Mode's double-mount (subscribe → unsubscribe → subscribe) is balanced and
// safe: the pair stays subscribed exactly while ≥1 consumer holds it. An optional
// seed `Query` is issued by the gateway on (re)subscribe.

import { useEffect, useRef } from "react";

import type { ProjectId, Query, Topic } from "@orc/protocol";
import { useGateway } from "./gateway-context";

/** A stable identity key for a topic (objects are re-created each render). */
function topicKeyOf(topic: Topic): string {
  return topic.topic === "Fleet" ? "Fleet" : `AgentStream:${topic.run}`;
}

export function useTopic(project: ProjectId, topic: Topic, seed: Query | null = null): void {
  const gateway = useGateway();
  const topicKey = topicKeyOf(topic);
  const seedId = seed?.id ?? null;

  // Latest topic/seed objects, read at (re)subscribe time without widening the deps.
  const topicRef = useRef(topic);
  topicRef.current = topic;
  const seedRef = useRef(seed);
  seedRef.current = seed;

  // topic/seed are value-identified by topicKey/seedId (their object identity changes
  // every render); the refs supply the latest objects without widening the deps, so
  // the effect re-subscribes only when the identity keys change (no resubscribe churn).
  useEffect(() => {
    return gateway.subscribeTopic(project, topicRef.current, seedRef.current);
  }, [gateway, project, topicKey, seedId]);
}
