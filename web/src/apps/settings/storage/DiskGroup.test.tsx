// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { PhysicalDiskDto } from "@/api/generated/PhysicalDiskDto";
import { DiskGroup } from "./DiskGroup";

const FLASH: PhysicalDiskDto = {
  name: "sdb", model: "SanDisk Ultra", serial: null, sizeBytes: 64e9, transport: "usb", rotational: false, removable: true, system: false,
  partitions: [{ name: "sdb1", fsType: "exfat", label: "PEN", uuid: null, sizeBytes: 64e9, mountPoint: null, totalBytes: null, usedBytes: null }],
  health: { status: "warning", temperatureCelsius: 40, powerOnHours: 10, attributes: [], issues: [{ code: "pending_sectors", severity: "warning", value: 3, name: null }] },
};

describe("DiskGroup", () => {
  it("shows the model, health, issues and a Mount button for a removable disk", () => {
    const onPartition = vi.fn();
    const onCheck = vi.fn();
    render(<DiskGroup disk={FLASH} busy={null} onCheck={onCheck} onPartition={onPartition} />);
    expect(screen.getByText("SanDisk Ultra")).toBeTruthy();
    expect(screen.getByText(/could not be read/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Mount" }));
    expect(onPartition).toHaveBeenCalledWith("sdb1", "mount");
    fireEvent.click(screen.getByRole("button", { name: "Check now" }));
    expect(onCheck).toHaveBeenCalledWith("sdb");
  });

  it("offers no partition buttons on the system disk", () => {
    render(<DiskGroup disk={{ ...FLASH, system: true }} busy={null} onCheck={() => {}} onPartition={() => {}} />);
    expect(screen.queryByRole("button", { name: "Mount" })).toBeNull();
    expect(screen.getByText("System")).toBeTruthy();
  });
});
