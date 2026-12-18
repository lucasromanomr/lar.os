// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { json } from "@/api/mocks/respond";
import { archiveSource } from "./archive";
import { automationInput, describeAutomation, EMPTY_AUTOMATION } from "./rules";
import { AddAutomationDialog } from "./AddAutomationDialog";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("volume archive", () => {
  it("limits the source, age and trigger", () => {
    const form = { ...EMPTY_AUTOMATION, name: "Events", source: "Media/Events", then: "archive" as const };
    for (const path of ["Media", "Media/../x", "Media/AppData", "Downloads/.partial", "Media/Restic", "AppData/x"]) {
      expect(archiveSource(path)).toBe(false);
    }
    expect(automationInput(form)).toBeNull();
    const input = { ...form, destination: { uuid: "12-ab", volume: "USB" } };
    expect(automationInput({ ...input, when: "above" })).toBeNull();
    expect(automationInput({ ...input, age: "0" })).toBeNull();
    expect(automationInput({ ...input, age: "3651" })).toBeNull();
    const rule = automationInput(input)!;
    expect(describeAutomation({ ...rule, id: 1, enabled: true, last: null }, () => "")).toContain("copy Media/Events to USB");
  });

  it("selects an existing folder and binds the rule to a mounted external UUID", async () => {
    const onAdded = vi.fn();
    setTransport((url, init) => {
      const u = new URL(url, "http://lar.test");
      if (u.pathname === "/api/v1/files/list") {
        const path = u.searchParams.get("path") ?? "";
        const folders = path === "" ? ["Media", "AppData"] : path === "Media" ? ["Media/Events", "Media/Backups"] : [];
        return Promise.resolve(json(200, { path, entries: folders.map((name) => ({ path: name, kind: "dir" })) }));
      }
      if (u.pathname === "/api/v1/disks") return Promise.resolve(json(200, { disks: [
        { transport: "usb", system: true, partitions: [{ fsType: "ext4", uuid: "a", mountPoint: "/Volumes/System" }] },
        { transport: "usb", system: false, partitions: [
          { fsType: "ext4", uuid: "ab-12", mountPoint: "/data/files/Volumes/USB" },
          { fsType: "ext4", uuid: "off", mountPoint: null },
          { fsType: "ext4", uuid: null, mountPoint: "/Volumes/Missing" },
          { fsType: "vfat", uuid: "fat", mountPoint: "/Volumes/Unsupported" },
        ] },
      ] }));
      if (u.pathname === "/api/v1/automations") return Promise.resolve(json(201, JSON.parse(String(init?.body))));
      return Promise.resolve(Response.error());
    });
    render(<AddAutomationDialog apps={[]} onAdded={onAdded} onClose={() => {}} />);
    const change = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
    const save = screen.getByRole("button", { name: "Save" }) as HTMLButtonElement;
    change("Name", "Events");
    change("Then", "archive");
    await screen.findByRole("option", { name: "Media" });
    expect(screen.queryByRole("option", { name: "AppData" })).toBeNull();
    change("Source folder in Files", "Media");
    await screen.findByRole("option", { name: "Media/Events" });
    expect(screen.queryByRole("option", { name: "Media/Backups" })).toBeNull();
    change("Source folder in Files", "Media/Events");
    expect(save.disabled).toBe(true);
    const disk = screen.getByLabelText("External drive") as HTMLSelectElement;
    expect(Array.from(disk.options, (o) => o.value)).toEqual(["", "ab-12"]);
    change("External drive", "ab-12");
    fireEvent.click(save);
    await waitFor(() => expect(onAdded).toHaveBeenCalledWith(expect.objectContaining({
      action: { kind: "archive", archive: { source: "Media/Events", volume: "USB", uuid: "ab-12", days: 30 } },
    })));
  });
});
