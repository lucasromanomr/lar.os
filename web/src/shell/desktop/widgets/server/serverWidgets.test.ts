import { describe, expect, it } from "vitest";
import type { AppUsageDto } from "@/api/generated/AppUsageDto";
import type { PhysicalDiskDto } from "@/api/generated/PhysicalDiskDto";
import { appRates, countMoods, healthMood, hottest, moodOf, worstHealth } from "./serverWidgets";

const usage = (rxBytes: number, txBytes: number): AppUsageDto => ({ cpuPercent: 1, memoryBytes: 1, network: { rxBytes, txBytes }, containers: [] });
const disk = (status: "healthy" | "warning" | "failing" | "unknown" | null, temp: number | null = null): PhysicalDiskDto => ({
  name: "sda",
  model: null,
  serial: null,
  sizeBytes: 1,
  transport: "usb",
  rotational: false,
  removable: false,
  system: false,
  partitions: [],
  health: status ? { status, temperatureCelsius: temp, powerOnHours: null, attributes: [], issues: [] } : null,
});

describe("appRates", () => {
  it("divides the bytes moved by the time between samples", () => {
    expect(appRates(usage(1000, 500), usage(6000, 1500), 5)).toEqual({ rx: 1000, tx: 200 });
  });

  it("needs two readings with network counters, and never goes negative after a restart", () => {
    expect(appRates(undefined, usage(1, 1), 5)).toBeNull();
    expect(appRates({ ...usage(0, 0), network: null }, usage(1, 1), 5)).toBeNull();
    expect(appRates(usage(9000, 9000), usage(10, 10), 5)).toEqual({ rx: 0, tx: 0 });
  });
});

describe("app moods", () => {
  it("groups presences into fine, off, busy and trouble", () => {
    expect(moodOf("running")).toBe("ok");
    expect(moodOf("stopped")).toBe("off");
    expect(moodOf("updating")).toBe("busy");
    expect(moodOf("partial")).toBe("bad");
    expect(countMoods(["running", "running", "error", "installing"])).toEqual({ ok: 2, off: 0, busy: 1, bad: 1 });
  });
});

describe("disk health", () => {
  it("reports the worst disk that has been read", () => {
    expect(worstHealth([disk("healthy"), disk("warning"), disk(null)])).toBe("warning");
    expect(worstHealth([disk("healthy"), disk("failing"), disk("unknown")])).toBe("failing");
    expect(worstHealth([disk(null)])).toBe("unknown");
    expect(healthMood("failing")).toBe("bad");
  });

  it("finds the hottest disk", () => {
    expect(hottest([disk("healthy", 38), disk("healthy", 45), disk(null)])).toBe(45);
    expect(hottest([disk("healthy")])).toBeNull();
  });
});
