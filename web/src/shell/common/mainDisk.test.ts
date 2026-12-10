import { describe, expect, it } from "vitest";
import { mainDisk } from "./mainDisk";

const disk = (mountPoint: string, totalBytes: number) => ({ mountPoint, device: "", fsType: "ext4", totalBytes, usedBytes: 0 });

describe("mainDisk", () => {
  it("picks the biggest disk", () => {
    expect(mainDisk([disk("/", 30), disk("/DATA", 900), disk("/boot", 1)])?.mountPoint).toBe("/DATA");
  });

  it("is undefined without disks", () => {
    expect(mainDisk([])).toBeUndefined();
  });
});
