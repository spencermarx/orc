// `Toaster` — the props-only toast queue surface (the R9 Rejected-toast lands here).
// A fixed bottom-right stack of `alert`-role notifications (the react-aria alert
// pattern: each toast is announced; an error toast is `assertive`). Props-only — the
// composition root reads the shell-store queue and binds `onDismiss`. **No optimistic
// rollback** sits behind this: a toast only *surfaces* a rejection (ADR-019).

import { X } from "lucide-react";

import { cn } from "../cn";
import { Button } from "../components/Button";
import { Icon } from "../components/Icon";
import { Text } from "../components/Text";

/** A toast view-model (mirrors the shell-store `Toast` shape; view-local, no hooks dep). */
export type ToastVM = {
  id: string;
  tone: "info" | "success" | "error";
  message: string;
};

export type ToasterProps = {
  toasts: readonly ToastVM[];
  onDismiss: (id: string) => void;
  className?: string;
};

const TONE_CLASS: Record<ToastVM["tone"], string> = {
  info: "border-seam-strong",
  success: "border-status-done",
  error: "border-status-blocked",
};

const TONE_TEXT: Record<ToastVM["tone"], "ink" | "status-done" | "status-blocked"> = {
  info: "ink",
  success: "status-done",
  error: "status-blocked",
};

export function Toaster({ toasts, onDismiss, className }: ToasterProps) {
  if (toasts.length === 0) return null;
  return (
    <div
      aria-label="Notifications"
      className={cn("pointer-events-none fixed bottom-4 right-4 z-30 flex flex-col gap-2", className)}
    >
      {toasts.map((toast) => (
        <div
          key={toast.id}
          role="alert"
          aria-live={toast.tone === "error" ? "assertive" : "polite"}
          data-testid="toast"
          className={cn(
            "pointer-events-auto flex max-w-sm items-start gap-2 rounded-panel border bg-surface-raised px-3 py-2",
            TONE_CLASS[toast.tone],
          )}
        >
          <Text variant="meta" treatment={TONE_TEXT[toast.tone]} className="min-w-0 flex-1">
            {toast.message}
          </Text>
          <Button
            tone="quiet"
            aria-label="Dismiss notification"
            onPress={() => onDismiss(toast.id)}
            className="-mr-1 -mt-0.5 px-1"
          >
            <Icon icon={X} size={14} />
          </Button>
        </div>
      ))}
    </div>
  );
}
