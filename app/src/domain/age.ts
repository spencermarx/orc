// A compact relative-age formatter — `created_at` (store Clock ms, a `bigint`) +
// `now` (ms) → "12s" / "5m" / "3h" / "2d". A pure total function (the caller supplies
// `now`, so the headless core never reads a clock). The bead-card footer renders it.

/** Format the elapsed time from a `created_at` (ms) to `now` (ms) as a compact label. */
export function formatAge(createdAtMs: bigint, nowMs: number): string {
  const seconds = Math.max(0, Math.floor((nowMs - Number(createdAtMs)) / 1000));
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h`;
  return `${Math.floor(hours / 24)}d`;
}
