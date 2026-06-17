// The R9 degraded-shell surfaces — props-only `view/`. The daemon-liveness render map
// is an exhaustive switch at the composition root (over the typed `ConnectionStatus`);
// these are the two pieces it mounts: a **non-blocking reconnect banner** (Reconnecting)
// and a **degraded overlay** (Disconnected). "Reliability is the product": the operator
// must always know the daemon is down — the overlay is **visible** and the dock/composer
// are disabled (never hidden), so there is no silently-dead-but-interactive surface.

import { PlugZap, Unplug } from "lucide-react";

import { cn } from "../cn";
import { Icon } from "../components/Icon";
import { Text } from "../components/Text";

/**
 * The Reconnecting banner — a thin, non-blocking strip (`--color-seam-reconnect`) at
 * the top of the frame. The shell stays navigable underneath; the live nub has halted
 * (the top bar drops it while not Connected), and the AgentStream shows the honest
 * "reconnected" seam on resume.
 */
export function ReconnectBanner({ className }: { className?: string }) {
  return (
    <div
      role="status"
      aria-live="polite"
      data-testid="reconnect-banner"
      className={cn(
        "pointer-events-none absolute inset-x-0 top-0 z-20 flex items-center justify-center gap-2 border-b border-seam-reconnect bg-seam-reconnect/15 px-3 py-1.5",
        className,
      )}
    >
      <Icon icon={PlugZap} size={14} className="text-seam-reconnect motion-safe:animate-pulse" />
      <Text variant="meta" treatment="seam-reconnect">
        Reconnecting to the daemon…
      </Text>
    </div>
  );
}

/**
 * The Disconnected overlay — a degraded scrim (`--color-shell-degraded`) over the whole
 * frame with a centered, honest status card. It is a non-modal `alert` (the chrome stays
 * visible beneath it); interactivity is removed by disabling the dock/composer, not by
 * hiding the surface.
 */
export function DisconnectedOverlay({ className }: { className?: string }) {
  return (
    <div
      role="alert"
      data-testid="disconnected-overlay"
      className={cn(
        "absolute inset-0 z-20 flex items-center justify-center bg-shell-degraded/20 backdrop-grayscale",
        className,
      )}
    >
      <div className="flex max-w-xs flex-col items-center gap-2 rounded-panel border border-shell-degraded bg-surface-raised px-5 py-4 text-center">
        <Icon icon={Unplug} size={20} className="text-shell-degraded" />
        <Text variant="body" treatment="shell-degraded" className="font-strong">
          Daemon disconnected
        </Text>
        <Text variant="meta" treatment="ink-tertiary">
          The local daemon link is down. The dock and composer are paused until it
          returns; nothing has been lost.
        </Text>
      </div>
    </div>
  );
}
