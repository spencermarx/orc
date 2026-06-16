// `Breadcrumb` — the canonical back-stack rendered segment-by-segment (the design's
// monospace path; chrome nouns via `relabel`, machine-truth ids from the route). The
// current segment is primary ink and inert (no box, no link); each ancestor segment
// is a quiet button that navigates to its canonical ancestor (the in-app back
// affordance — NOT raw browser history). Props-only: the labels, ids, and `onSelect`
// handlers are resolved by the composition root.

import { ChevronRight } from "lucide-react";

import { cn } from "../cn";
import { Icon } from "../components/Icon";
import { Text } from "../components/Text";
import type { BreadcrumbSegmentVM } from "./types";

export type BreadcrumbProps = {
  segments: readonly BreadcrumbSegmentVM[];
  className?: string;
};

export function Breadcrumb({ segments, className }: BreadcrumbProps) {
  return (
    <nav aria-label="Breadcrumb" className={cn("min-w-0", className)}>
      <ol className="flex min-w-0 items-center gap-1">
        {segments.map((segment, index) => (
          <li key={`${segment.label}:${segment.id ?? "root"}`} className="flex min-w-0 items-center gap-1">
            {index > 0 && (
              <Icon icon={ChevronRight} size={12} className="text-ink-quaternary" />
            )}
            <Segment segment={segment} />
          </li>
        ))}
      </ol>
    </nav>
  );
}

function Segment({ segment }: { segment: BreadcrumbSegmentVM }) {
  // The machine-truth id reads in mono; the chrome noun is the sans label — primary
  // ink on the current node, quiet on the clickable ancestors.
  const body = (
    <span className="flex min-w-0 items-baseline gap-1">
      <Text variant="meta" treatment={segment.isCurrent ? "ink" : undefined} truncate>
        {segment.label}
      </Text>
      {segment.id !== null && (
        <Text variant="term" treatment={segment.isCurrent ? "ink" : "ink-secondary"} truncate>
          {segment.id}
        </Text>
      )}
    </span>
  );

  if (segment.isCurrent || segment.onSelect === undefined) {
    return (
      <span aria-current={segment.isCurrent ? "page" : undefined} className="min-w-0">
        {body}
      </span>
    );
  }

  return (
    <button
      type="button"
      onClick={segment.onSelect}
      className="min-w-0 rounded-control px-1 outline-none transition-colors hover:opacity-80 focus-visible:ring-2 focus-visible:ring-ring-focus"
    >
      {body}
    </button>
  );
}
