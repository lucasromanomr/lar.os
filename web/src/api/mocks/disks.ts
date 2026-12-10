// Mock of `/api/v1/disks`: an NVMe system disk, a USB hard drive in warning and a flash drive.
import type { DiskAlertDto } from "../generated/DiskAlertDto";
import type { DiskListDto } from "../generated/DiskListDto";
import type { PhysicalDiskDto } from "../generated/PhysicalDiskDto";
import { failure, json, type MockRoute, noContent } from "./respond";

const GB = 1000 ** 3;

const disks: PhysicalDiskDto[] = [
  {
    name: "nvme0n1", model: "Samsung 980 500GB", serial: "S64DNX0R123", sizeBytes: 500 * GB, transport: "nvme",
    rotational: false, removable: false, system: true,
    partitions: [
      { name: "nvme0n1p1", fsType: "vfat", label: "bootfs", uuid: "4E2A-1C3B", sizeBytes: 0.5 * GB, mountPoint: "/boot/firmware", totalBytes: 0.5 * GB, usedBytes: 0.07 * GB },
      { name: "nvme0n1p2", fsType: "ext4", label: "rootfs", uuid: "b1c2", sizeBytes: 499 * GB, mountPoint: "/", totalBytes: 491 * GB, usedBytes: 131 * GB },
    ],
    health: { status: "healthy", temperatureCelsius: 41, powerOnHours: 5210, attributes: [], issues: [] },
  },
  {
    name: "sda", model: "WD Elements 4TB", serial: "WX12D3456", sizeBytes: 4000 * GB, transport: "usb",
    rotational: true, removable: false, system: false,
    partitions: [
      { name: "sda1", fsType: "ext4", label: "Storage", uuid: "9f8e", sizeBytes: 4000 * GB, mountPoint: "/DATA/Volumes/Storage", totalBytes: 3937 * GB, usedBytes: 3310 * GB },
    ],
    health: {
      status: "warning", temperatureCelsius: 44, powerOnHours: 18_420,
      attributes: [{ name: "reallocatedSectors", value: 8 }],
      issues: [{ code: "reallocated_sectors", severity: "warning", value: 8, name: null }],
    },
  },
  {
    name: "sdb", model: "SanDisk Ultra", serial: null, sizeBytes: 64 * GB, transport: "usb",
    rotational: false, removable: true, system: false,
    partitions: [{ name: "sdb1", fsType: "exfat", label: "PENDRIVE", uuid: "12AB-34CD", sizeBytes: 64 * GB, mountPoint: null, totalBytes: null, usedBytes: null }],
    health: { status: "unknown", temperatureCelsius: null, powerOnHours: null, attributes: [], issues: [{ code: "smart_unsupported", severity: "unknown", value: null, name: null }] },
  },
];

const alerts: DiskAlertDto[] = [
  {
    id: 3, disk: "sda", model: "WD Elements 4TB", serial: "WX12D3456", previous: "healthy", current: "warning",
    issues: ["reallocated_sectors"], createdAt: new Date(Date.now() - 2 * 86_400_000).toISOString(), dismissed: false,
  },
];

function setMounted(name: string, mounted: boolean): Response {
  const partition = disks.flatMap((d) => d.partitions).find((p) => p.name === name);
  if (!partition) return failure(404, "not_found", "partition not found");
  if (mounted === (partition.mountPoint !== null)) return failure(409, "conflict", "already in that state");
  partition.mountPoint = mounted ? `/DATA/Volumes/${partition.label ?? name}` : null;
  partition.totalBytes = mounted ? partition.sizeBytes : null;
  partition.usedBytes = mounted ? Math.round(partition.sizeBytes * 0.31) : null;
  return mounted ? json(200, { mountPoint: partition.mountPoint }) : noContent();
}

/** Answers the disks routes. */
export const disksMock: MockRoute = (method, url) => {
  const path = url.pathname.replace(/^\/api\/v1\/disks/, "");
  if (path === url.pathname) return undefined;
  if (path === "" || path === "/") {
    const list: DiskListDto = { checkedAt: new Date(Date.now() - 40 * 60_000).toISOString(), disks };
    return json(200, list);
  }
  if (path === "/alerts") return json(200, alerts);
  const dismiss = /^\/alerts\/(\d+)\/dismiss$/.exec(path);
  if (dismiss && method === "POST") {
    const alert = alerts.find((a) => a.id === Number(dismiss[1]));
    if (alert) alert.dismissed = true;
    return noContent();
  }
  const [, name, action] = path.split("/");
  if (action === "health") {
    const disk = disks.find((d) => d.name === name);
    return disk?.health ? json(200, disk.health) : failure(404, "not_found", "disk not found");
  }
  if (name && (action === "mount" || action === "unmount")) return setMounted(name, action === "mount");
  return undefined;
};
