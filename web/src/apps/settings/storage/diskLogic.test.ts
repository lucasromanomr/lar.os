import { describe, expect, it } from "vitest";
import type { PartitionDto } from "@/api/generated/PartitionDto";
import type { PhysicalDiskDto } from "@/api/generated/PhysicalDiskDto";
import { healthTone, issueKey, partitionAction, partitionPercent } from "./diskLogic";

const PART: PartitionDto = { name: "sdb1", fsType: "exfat", label: "USB", uuid: null, sizeBytes: 100, mountPoint: null, totalBytes: null, usedBytes: null };
const DISK: PhysicalDiskDto = {
  name: "sdb", model: null, serial: null, sizeBytes: 100, transport: "usb", rotational: false, removable: true,
  system: false, partitions: [PART], health: null,
};

describe("partitionAction", () => {
  it("offers mount for a known file system on a removable disk", () => {
    expect(partitionAction(DISK, PART)).toBe("mount");
    expect(partitionAction(DISK, { ...PART, fsType: "swap" })).toBeNull();
    expect(partitionAction(DISK, { ...PART, fsType: null })).toBeNull();
  });

  it("offers eject only for mounts under Volumes", () => {
    expect(partitionAction(DISK, { ...PART, mountPoint: "/DATA/Volumes/USB" })).toBe("unmount");
    expect(partitionAction(DISK, { ...PART, mountPoint: "/media/usb" })).toBeNull();
  });

  it("never offers anything on system or internal disks", () => {
    expect(partitionAction({ ...DISK, system: true }, PART)).toBeNull();
    expect(partitionAction({ ...DISK, removable: false, transport: "sata" }, PART)).toBeNull();
    expect(partitionAction({ ...DISK, removable: false, transport: "usb" }, PART)).toBe("mount");
  });
});

describe("partitionPercent", () => {
  it("is the share in use, or null while unmounted", () => {
    expect(partitionPercent({ ...PART, totalBytes: 200, usedBytes: 50 })).toBe(25);
    expect(partitionPercent(PART)).toBeNull();
    expect(partitionPercent({ ...PART, totalBytes: 0, usedBytes: 0 })).toBeNull();
  });
});

describe("labels", () => {
  it("maps health to badge tones and issue codes to keys", () => {
    expect(healthTone("failing")).toBe("danger");
    expect(healthTone("unknown")).toBe("neutral");
    expect(issueKey("pending_sectors")).toBe("settings.storage.issue.pendingSectors");
    expect(issueKey("brand_new_code")).toBe("settings.storage.issue.other");
  });
});
