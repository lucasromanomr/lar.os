// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { MoveData } from "./MoveData";

const api = vi.hoisted(() => ({ dataLocation: vi.fn(), moveData: vi.fn(), list: vi.fn() }));
vi.mock("@/api/appJobs", () => ({ jobsApi: api, canStreamEvents: false }));
vi.mock("@/api/disks", () => ({ disksApi: api }));
const props = { appId: "photos", busy: false, running: true, refresh: "1" };
const disk = {
  fsType: "ext4", uuid: "aa-bb", mountPoint: "/DATA/Volumes/SSD", totalBytes: 2048, usedBytes: 1024,
};

beforeEach(() => {
  vi.clearAllMocks();
  api.dataLocation.mockResolvedValue(null);
  api.list.mockResolvedValue({
    disks: [
      { system: true, partitions: [disk] },
      { system: false, partitions: [disk, { ...disk, fsType: "exfat" }, { ...disk, mountPoint: null }] },
    ],
  });
});

it("confirms the interruption and sends only the selected filesystem UUID", async () => {
  api.moveData.mockResolvedValue({ jobId: 13, appId: "photos" });
  render(<MoveData {...props} />);
  fireEvent.click(await screen.findByText("Move to another disk"));
  const selector = await screen.findByRole("combobox");
  expect(screen.getAllByRole("option")).toHaveLength(2);
  expect(selector.textContent).toContain("SSD");
  expect(screen.queryByText("Stop, copy and restart")).toBeNull();
  fireEvent.change(selector, { target: { value: "aa-bb" } });
  expect(screen.getByText(/The original stays in Files/)).toBeTruthy();
  expect(api.moveData).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Stop, copy and restart"));
  await waitFor(() => expect(api.moveData).toHaveBeenCalledWith("photos", "aa-bb"));
});

it("shows the active location and never offers a second move", async () => {
  api.dataLocation.mockResolvedValue("Volumes/SSD/LarOS-photos/data");
  render(<MoveData {...props} />);
  expect(await screen.findByText("Volumes/SSD/LarOS-photos/data")).toBeTruthy();
  expect(screen.queryByText("Move to another disk")).toBeNull();
  expect(api.list).not.toHaveBeenCalled();
});

it("keeps the button disabled for an app that is not running", async () => {
  render(<MoveData {...props} running={false} />);
  const button = await screen.findByRole("button", { name: "Move to another disk" });
  expect(button.hasAttribute("disabled")).toBe(true);
});
