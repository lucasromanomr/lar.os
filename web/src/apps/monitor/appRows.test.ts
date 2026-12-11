import { describe, expect, it } from "vitest";
import { sortAppRows } from "./appRows";
import type { AppUsageRow } from "./useAppsUsage";

const row = (id: string, cpu: number, memory: number, rate: number | null): AppUsageRow => ({
  id,
  usage: { cpuPercent: cpu, memoryBytes: memory, network: null, containers: [] },
  rate: rate === null ? null : { down: rate, up: 1 },
});

const rows = [row("b", 1, 300, null), row("a", 5, 100, 10), row("c", 1, 900, 500)];
const ids = (list: AppUsageRow[]) => list.map((r) => r.id);

describe("sortAppRows", () => {
  it("puts the biggest first by the chosen measure", () => {
    expect(ids(sortAppRows(rows, "cpu", (id) => id))).toEqual(["a", "b", "c"]);
    expect(ids(sortAppRows(rows, "memory", (id) => id))).toEqual(["c", "b", "a"]);
  });

  it("puts apps without a known speed last when sorting by network", () => {
    expect(ids(sortAppRows(rows, "network", (id) => id))).toEqual(["c", "a", "b"]);
  });
});
