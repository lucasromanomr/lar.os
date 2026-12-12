import type { CloudDriveList } from "@/api/cloudDrives";

/** Manual exports and automatic copies use the same writable connections. */
export function writableDrives(list: CloudDriveList | null) {
  return list?.drives
    .filter((d) => !d.readOnly && d.provider === "googleDrive" && (d.state === "connected" || d.state === "mounted"))
    .map((d) => ({ value: String(d.id), label: d.name })) ?? [];
}
