import { useSyncExternalStore } from "react";
import type { SystemMetrics } from "@/api/contracts";
import { getSamples, subscribe } from "./metricsStore";

/** Recent samples, oldest first (empty until the first one arrives). */
export function useMetricsHistory(): readonly SystemMetrics[] {
  return useSyncExternalStore(subscribe, getSamples, getSamples);
}

/** The latest sample, or null before the first one. */
export function useMetrics(): SystemMetrics | null {
  const samples = useMetricsHistory();
  return samples.at(-1) ?? null;
}
