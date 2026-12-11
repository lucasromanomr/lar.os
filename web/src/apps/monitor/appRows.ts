// Order of the Apps tab: biggest first by the chosen measure, then by name.
import type { AppUsageRow } from "./useAppsUsage";

/** What the Apps tab sorts by; `network` is download plus upload speed. */
export type AppSort = "cpu" | "memory" | "network";

function measure(row: AppUsageRow, sort: AppSort): number {
  if (sort === "cpu") return row.usage.cpuPercent;
  if (sort === "memory") return row.usage.memoryBytes;
  return row.rate ? row.rate.down + row.rate.up : -1;
}

/** `rows` biggest first; ties by the shown name, so the order holds still between readings. */
export function sortAppRows(rows: readonly AppUsageRow[], sort: AppSort, nameOf: (id: string) => string): AppUsageRow[] {
  return [...rows].sort((a, b) => measure(b, sort) - measure(a, sort) || nameOf(a.id).localeCompare(nameOf(b.id)));
}
