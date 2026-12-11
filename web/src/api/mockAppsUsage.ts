// Fake `GET /api/v1/apps/usage` for mock mode: counters that grow with the clock, so the
// Monitor shows steady download and upload speeds.
import type { AppDto } from "./generated/AppDto";
import type { AppUsageDto } from "./generated/AppUsageDto";
import type { AppUsageEntryDto } from "./generated/AppUsageEntryDto";

const MIB = 1024 ** 2;

/** One app's usage; `seed` varies the numbers between apps. */
export function mockUsage(seed: number, hostNetwork = false): AppUsageDto {
  // Seconds into the day, so the totals look like a running app's (gigabytes, not terabytes).
  const seconds = (Date.now() / 1000) % 86_400;
  const network = hostNetwork
    ? null
    : { rxBytes: Math.round(seconds * 180_000 * seed), txBytes: Math.round(seconds * 24_000 * seed) };
  const memoryBytes = (120 + 140 * seed) * MIB;
  const cpuPercent = 1.2 * seed + 0.4;
  return { cpuPercent, memoryBytes, network, containers: [{ name: "main", service: "main", cpuPercent, memoryBytes, memoryLimitBytes: 8 * 1024 ** 3, network }] };
}

const STOPPED: AppUsageDto = { cpuPercent: 0, memoryBytes: 0, network: null, containers: [] };

/** Usage of each installed app: stopped ones read zero, the imported one uses the host network. */
export function mockUsageEntries(apps: readonly AppDto[]): AppUsageEntryDto[] {
  return apps.map((app, i) => ({
    id: app.id,
    usage: app.status === "stopped" ? STOPPED : mockUsage(i + 1, app.source.kind === "imported"),
  }));
}
