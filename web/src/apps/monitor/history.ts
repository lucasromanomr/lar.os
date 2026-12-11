import type { HistoryPointDto } from "@/api/generated/HistoryPointDto";

/** What the Overview charts: the live samples, or one of the server's stored windows. */
export type Span = "live" | "hour" | "day" | "week";

/** The chart lines of a stored window, one value per bucket. */
export type HistorySeries = {
  cpu: number[];
  memoryBytes: number[];
  temperature: number[];
  rx: number[];
  tx: number[];
  larCpu: number[];
  larMemory: number[];
};

/**
 * Splits stored points into chart lines. Memory comes back as a share and is drawn in bytes of
 * today's total, like the live card; a bucket without a sensor reading draws as 0.
 */
export function historySeries(points: readonly HistoryPointDto[], memoryTotalBytes: number): HistorySeries {
  return {
    cpu: points.map((p) => p.cpuPercent),
    memoryBytes: points.map((p) => (p.memoryPercent / 100) * memoryTotalBytes),
    temperature: points.map((p) => p.temperatureCelsius ?? 0),
    rx: points.map((p) => p.rxBytesPerSec),
    tx: points.map((p) => p.txBytesPerSec),
    larCpu: points.map((p) => p.larCpuPercent),
    larMemory: points.map((p) => p.larMemoryBytes),
  };
}

/** Largest value, 0 for an empty line. */
export const peak = (values: readonly number[]) => Math.max(0, ...values);

/** Mean value, 0 for an empty line. */
export const average = (values: readonly number[]) => (values.length ? values.reduce((a, b) => a + b, 0) / values.length : 0);
