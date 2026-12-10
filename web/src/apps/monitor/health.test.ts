import { describe, expect, it } from "vitest";
import type { SystemMetrics } from "@/api/contracts";
import { healthOf } from "./health";

const base: SystemMetrics = {
  cpu: { totalPercent: 10, perCorePercent: [10] },
  memory: { totalBytes: 100, usedBytes: 20, swapTotalBytes: 0, swapUsedBytes: 0 },
  disks: [{ mountPoint: "/", device: "sda", fsType: "ext4", totalBytes: 100, usedBytes: 10 }],
  network: [],
  temperatureCelsius: 45,
};

describe("healthOf", () => {
  it("is fine when nothing is high", () => {
    expect(healthOf(base)).toEqual({ level: "ok", key: "monitor.health.ok" });
  });

  it("reports a warning before it becomes critical", () => {
    expect(healthOf({ ...base, cpu: { totalPercent: 85, perCorePercent: [] } }).level).toBe("warning");
    expect(healthOf({ ...base, cpu: { totalPercent: 97, perCorePercent: [] } }).level).toBe("critical");
  });

  it("puts any critical problem ahead of a more urgent warning", () => {
    const disks = [{ ...base.disks[0]!, usedBytes: 85 }];
    const h = healthOf({ ...base, disks, memory: { ...base.memory, usedBytes: 95 } });
    expect(h).toEqual({ level: "critical", key: "monitor.health.memory" });
  });

  it("does not care about a missing temperature sensor", () => {
    expect(healthOf({ ...base, temperatureCelsius: null }).level).toBe("ok");
  });
});
