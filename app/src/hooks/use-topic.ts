// `useTopic` — a mount-scoped subscription to a `(project, topic)` pair over the
// gateway's ref-counted `subscribeTopic`. The ref-count is gateway-owned, so React 19
// Strict-Mode's double-mount (subscribe → unsubscribe → subscribe) is balanced and
// safe: the pair stays subscribed exactly while ≥1 consumer holds it. Cold seeds are
// the gateway's concern (the BF-3 `RecentActivity` issued on a Fleet subscribe); a
// standing point-query is `useQuery`. (`subscribeTopic` carried a generic `seed` param
// before BF-3; it is gone — no caller passed it — per direct-cutover discipline.)

import { useEffect, useRef } from "react";

import type { ProjectId, Topic } from "@orc/protocol";
import { useGateway } from "./gateway-context";

/** A stable identity key for a topic (objects are re-created each render). */
function topicKeyOf(topic: Topic): string {
  return topic.topic === "Fleet" ? "Fleet" : `AgentStream:${topic.run}`;
}

export function useTopic(project: ProjectId, topic: Topic): void {
  const gateway = useGateway();
  const topicKey = topicKeyOf(topic);

  // The topic object is re-created each render; the ref supplies the latest object at
  // (re)subscribe time without widening the deps, so the effect re-subscribes only when
  // the identity key changes (no resubscribe churn).
  const topicRef = useRef(topic);
  topicRef.current = topic;

  useEffect(() => {
    return gateway.subscribeTopic(project, topicRef.current);
  }, [gateway, project, topicKey]);
}
