// Mock of `/api/v1/system/history`: a made-up day shape (busier in the evening), repeated.
import type { HistoryDto } from "../generated/HistoryDto";
import type { HistoryPointDto } from "../generated/HistoryPointDto";
import { json, type MockRoute } from "./respond";

const BUCKETS = { hour: [60, 60], day: [300, 288], week: [3600, 168] } as const;

function point(at: number, i: number): HistoryPointDto {
  const hour = new Date(at * 1000).getHours();
  const busy = hour >= 18 && hour <= 23 ? 1 : 0.4;
  const wave = (Math.sin(i / 5) + 1) / 2;
  return {
    at, cpuPercent: 8 + 30 * busy * wave, memoryPercent: 38 + 6 * busy + 2 * wave, temperatureCelsius: 44 + 9 * busy * wave,
    rxBytesPerSec: Math.round(200_000 + 1_500_000 * busy * wave), txBytesPerSec: Math.round(40_000 + 200_000 * busy * wave),
    larCpuPercent: 0.4 + 0.6 * wave, larMemoryBytes: 34_000_000 + Math.round(4_000_000 * wave),
  };
}

/** Answers every range with a full set of buckets ending now. */
export const historyMock: MockRoute = (method, url) => {
  if (method !== "GET" || url.pathname !== "/api/v1/system/history") return undefined;
  const range = (url.searchParams.get("range") ?? "hour") as keyof typeof BUCKETS;
  const [bucket, count] = BUCKETS[range] ?? BUCKETS.hour;
  const last = Math.floor(Date.now() / 1000 / bucket) * bucket;
  const points = Array.from({ length: count }, (_, i) => point(last - (count - 1 - i) * bucket, i));
  const body: HistoryDto = { range, bucketSeconds: bucket, points };
  return json(200, body);
};
