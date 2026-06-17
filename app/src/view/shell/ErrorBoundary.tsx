// The R9 error boundaries — the **one legitimate class-component use** (React has no
// hooks equivalent for `componentDidCatch`). A render throw is contained to a region:
// the boundary swaps that region for a recoverable, props-only `ErrorSurface` while the
// shell **chrome** (nav, dock, connection seam) — which lives OUTSIDE the boundary —
// survives. Two placements compose: a `RouteErrorBoundary` wraps each shell's route
// `<Outlet/>` region, and a top-level `AppErrorBoundary` in `AppRoot` is the last resort.
//
// `resetKeys` recover automatically: the composition root passes the route key, so
// navigating away from a broken route clears the boundary (the region heals on its own).

import { Component, type ErrorInfo, type ReactNode } from "react";

import { RotateCcw, TriangleAlert } from "lucide-react";

import { cn } from "../cn";
import { Button } from "../components/Button";
import { Icon } from "../components/Icon";
import { Text } from "../components/Text";

/** The recoverable error surface a boundary renders in place of the throwing region. */
export function ErrorSurface({
  title = "This area hit an error",
  detail,
  onRetry,
  className,
}: {
  title?: string;
  detail?: string;
  onRetry?: () => void;
  className?: string;
}) {
  return (
    <div
      role="alert"
      data-testid="error-surface"
      className={cn(
        "flex h-full min-h-0 flex-col items-center justify-center gap-3 p-6 text-center",
        className,
      )}
    >
      <Icon icon={TriangleAlert} size={22} className="text-status-blocked" />
      <Text variant="body" treatment="status-blocked" className="font-strong">
        {title}
      </Text>
      {detail && (
        <Text variant="meta" treatment="ink-tertiary" className="max-w-sm">
          {detail}
        </Text>
      )}
      {onRetry && (
        <Button tone="neutral" onPress={onRetry} className="gap-1.5">
          <Icon icon={RotateCcw} size={14} />
          Try again
        </Button>
      )}
    </div>
  );
}

export type ErrorBoundaryProps = {
  children: ReactNode;
  /** A label for the contained region (shown in the fallback). */
  regionLabel?: string;
  /** Changing any key resets the boundary (e.g. the route path → heal on navigation). */
  resetKeys?: readonly unknown[];
  /** Optional custom fallback; defaults to the recoverable `ErrorSurface`. */
  fallback?: (reset: () => void, error: Error) => ReactNode;
};

type ErrorBoundaryState = { error: Error | null };

export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  override state: ErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { error };
  }

  override componentDidUpdate(prev: ErrorBoundaryProps): void {
    // Auto-recover when a reset key changes (navigation away from the broken region).
    if (this.state.error !== null && !sameKeys(prev.resetKeys, this.props.resetKeys)) {
      this.reset();
    }
  }

  override componentDidCatch(error: Error, info: ErrorInfo): void {
    // The boundary is the containment seam; surface the throw for diagnostics only.
    console.error("ErrorBoundary caught a render error", error, info);
  }

  reset = (): void => this.setState({ error: null });

  override render(): ReactNode {
    const { error } = this.state;
    if (error === null) return this.props.children;
    if (this.props.fallback) return this.props.fallback(this.reset, error);
    return (
      <ErrorSurface
        title={this.props.regionLabel ? `${this.props.regionLabel} hit an error` : undefined}
        detail={error.message}
        onRetry={this.reset}
      />
    );
  }
}

function sameKeys(a: readonly unknown[] = [], b: readonly unknown[] = []): boolean {
  return a.length === b.length && a.every((v, i) => Object.is(v, b[i]));
}
