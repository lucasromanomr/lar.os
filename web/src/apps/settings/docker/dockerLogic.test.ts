import { describe, expect, it } from "vitest";
import type { CategoryUsageDto } from "@/api/generated/CategoryUsageDto";
import type { DockerSpaceDto } from "@/api/generated/DockerSpaceDto";
import { barSegments, defaultScope, groupPlan, isEmptyScope, shortName, totalBytes } from "./dockerLogic";

const usage = (sizeBytes: number): CategoryUsageDto => ({ count: 1, sizeBytes, unusedCount: 0, unusedBytes: 0, reclaimableCount: 0, reclaimableBytes: 0 });
const space = (images: number, containers: number, volumes: number, buildCache: number): DockerSpaceDto => ({
  images: usage(images), containers: usage(containers), volumes: usage(volumes), buildCache: usage(buildCache), reclaimableBytes: 0,
});

describe("scope", () => {
  it("starts with everything but volumes", () => {
    expect(defaultScope()).toEqual({ images: true, stoppedContainers: true, buildCache: true, volumes: false });
    expect(isEmptyScope(defaultScope())).toBe(false);
    expect(isEmptyScope({ images: false, stoppedContainers: false, buildCache: false, volumes: false })).toBe(true);
  });
});

describe("barSegments", () => {
  it("splits the bar by size and keeps small categories visible", () => {
    const segments = barSegments(space(700, 1, 299, 0));
    expect(totalBytes(space(700, 1, 299, 0))).toBe(1000);
    expect(segments.map((s) => s.category.usage)).toEqual(["containers", "images", "volumes"]);
    expect(segments[0]?.percent).toBeGreaterThan(1.5);
    expect(segments.reduce((sum, s) => sum + s.percent, 0)).toBeCloseTo(100);
  });

  it("is empty when Docker holds nothing", () => {
    expect(barSegments(space(0, 0, 0, 0))).toEqual([]);
  });
});

describe("groupPlan", () => {
  it("groups by category in removal order, largest first, with what stays", () => {
    const groups = groupPlan({
      remove: [
        { kind: "image", id: "a", name: "a", sizeBytes: 10 },
        { kind: "image", id: "b", name: "b", sizeBytes: 30 },
        { kind: "container", id: "c", name: "c", sizeBytes: 5 },
      ],
      kept: [{ item: { kind: "volume", id: "v", name: "v", sizeBytes: 1 }, reason: "legacy" }],
      reclaimableBytes: 45,
    });
    expect(groups.map((g) => g.category.kind)).toEqual(["container", "image", "volume"]);
    expect(groups[1]?.remove.map((i) => i.id)).toEqual(["b", "a"]);
    expect(groups[1]?.bytes).toBe(40);
    expect(groups[2]?.kept[0]?.reason).toBe("legacy");
  });
});

describe("shortName", () => {
  it("cuts image ids and anonymous volume names to 12 characters", () => {
    expect(shortName(`sha256:${"ab".repeat(32)}`)).toBe("abababababab");
    expect(shortName("c".repeat(64))).toBe("cccccccccccc");
    expect(shortName("nginx:1.27")).toBe("nginx:1.27");
  });
});
