// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import { AppsUsage } from "./AppsUsage";
import { setMonitorColumns } from "./useMonitorColumns";
import { DEFAULT_COLUMNS } from "./columns";

const usage = vi.fn();
vi.mock("@/api/apps", () => ({ appsApi: { usage: () => usage() } }));
vi.mock("@/lib/appJobs/usePresence", () => ({
  usePresence: () => ({ apps: [{ appId: "tube", appName: "Tube", appIcon: null }], dockerAvailable: true, loaded: true }),
}));

const running = { cpuPercent: 12, memoryBytes: 2048, network: { rxBytes: 5 * 1024 ** 2, txBytes: 1024 }, containers: [{}] };
const stopped = { cpuPercent: 0, memoryBytes: 0, network: null, containers: [] };

describe("AppsUsage", () => {
  beforeEach(() => {
    usage.mockReset();
    setMonitorColumns(DEFAULT_COLUMNS);
  });

  it("lists apps by their shown name and marks stopped ones", async () => {
    usage.mockResolvedValue([{ id: "tube", usage: running }, { id: "wiki", usage: stopped }]);
    render(<AppsUsage />);
    expect(await screen.findByText("Tube")).toBeTruthy();
    expect(screen.getByText("wiki")).toBeTruthy();
    expect(screen.getByText("Stopped")).toBeTruthy();
    expect(screen.getByRole("columnheader", { name: "Download" })).toBeTruthy();
    expect(screen.queryByRole("columnheader", { name: "Received" })).toBeNull();
  });

  it("adds a column picked from the Columns menu", async () => {
    usage.mockResolvedValue([{ id: "tube", usage: running }]);
    render(<AppsUsage />);
    await screen.findByText("Tube");
    fireEvent.keyDown(screen.getByRole("button", { name: "Columns" }), { key: "Enter" });
    fireEvent.click(screen.getByRole("menuitemcheckbox", { name: "Received" }));
    // The menu stays open for more ticks; the table behind it already follows.
    expect(screen.getByRole("menuitemcheckbox", { name: "Received" }).getAttribute("aria-checked")).toBe("true");
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    expect(screen.getByRole("columnheader", { name: "Received" })).toBeTruthy();
    expect(screen.getByText("5 MB")).toBeTruthy();
  });

  it("says when Docker is down", async () => {
    usage.mockRejectedValue(new ApiError(503, "unavailable", "docker"));
    render(<AppsUsage />);
    expect(await screen.findByText("Docker is not answering")).toBeTruthy();
  });
});
