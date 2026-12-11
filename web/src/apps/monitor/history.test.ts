import { describe, expect, it } from "vitest";
import { average, historySeries, peak } from "./history";

const point = (cpu: number, memory: number, temp: number | null) => ({
  at: 0, cpuPercent: cpu, memoryPercent: memory, temperatureCelsius: temp, rxBytesPerSec: 10, txBytesPerSec: 1, larCpuPercent: 0.5, larMemoryBytes: 30,
});

describe("historySeries", () => {
  it("draws memory in bytes of the total and missing sensors as 0", () => {
    const s = historySeries([point(10, 25, 40), point(30, 50, null)], 8000);
    expect(s.cpu).toEqual([10, 30]);
    expect(s.memoryBytes).toEqual([2000, 4000]);
    expect(s.temperature).toEqual([40, 0]);
    expect(s.larMemory).toEqual([30, 30]);
  });

  it("averages and peaks empty lines as 0", () => {
    expect(average([])).toBe(0);
    expect(peak([])).toBe(0);
    expect(average([1, 3])).toBe(2);
    expect(peak([1, 3])).toBe(3);
  });
});
