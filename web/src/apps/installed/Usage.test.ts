import { describe, expect, it } from "vitest";
import { memoryLimit } from "./Usage";

const container = (memoryLimitBytes: number) => ({ name: "c", service: null, cpuPercent: 0, memoryBytes: 0, memoryLimitBytes });

describe("memoryLimit", () => {
  it("adds up the containers' limits", () => {
    expect(memoryLimit({ cpuPercent: 0, memoryBytes: 0, containers: [container(100), container(50)] })).toBe(150);
  });

  it("is null when no container reports one", () => {
    expect(memoryLimit({ cpuPercent: 0, memoryBytes: 0, containers: [container(0)] })).toBeNull();
    expect(memoryLimit({ cpuPercent: 0, memoryBytes: 0, containers: [] })).toBeNull();
  });
});
