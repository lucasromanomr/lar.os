// Network speed of an app from two readings of its byte counters.

/** Bytes received and sent since the app's containers started. */
export type Totals = { rxBytes: number; txBytes: number };
/** Bytes per second, received (`down`) and sent (`up`). */
export type Rate = { down: number; up: number };

/**
 * Speed between two readings `seconds` apart, or `null` when it can't be told: no earlier
 * reading, no network of its own, or a counter went back (a container restarted).
 */
export function rateOf(before: Totals | null | undefined, after: Totals | null, seconds: number): Rate | null {
  if (!before || !after || seconds <= 0) return null;
  const down = after.rxBytes - before.rxBytes;
  const up = after.txBytes - before.txBytes;
  if (down < 0 || up < 0) return null;
  return { down: down / seconds, up: up / seconds };
}
