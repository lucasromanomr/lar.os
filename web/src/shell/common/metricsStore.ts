// One live metrics stream shared by every widget and app on the page, with the last samples
// kept for charts. The stream opens with the first subscriber and closes with the last.

import { subscribeMetrics } from "@/api/client";
import type { SystemMetrics } from "@/api/contracts";

/** Samples kept for history charts (about two minutes at one sample every two seconds). */
export const HISTORY_SIZE = 60;

let samples: readonly SystemMetrics[] = [];
/** True after a failed fetch and until the next sample: the samples are missing or out of date. */
let failing = false;
const listeners = new Set<() => void>();
let stop: (() => void) | null = null;

function notify(): void {
  for (const listener of listeners) listener();
}

function push(sample: SystemMetrics): void {
  samples = [...samples.slice(-(HISTORY_SIZE - 1)), sample];
  failing = false;
  notify();
}

function fail(): void {
  if (failing) return;
  failing = true;
  notify();
}

export function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  stop ??= subscribeMetrics(push, fail);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) {
      stop?.();
      stop = null;
      failing = false;
    }
  };
}

export function getSamples(): readonly SystemMetrics[] {
  return samples;
}

export function getFailing(): boolean {
  return failing;
}
