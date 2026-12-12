// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AppProtectionDto } from "@/api/generated/AppProtectionDto";
import { ProtectionPage } from "./ProtectionPage";

const api = vi.hoisted(() => ({ get: vi.fn(), save: vi.fn(), recover: vi.fn(), restore: vi.fn() }));
vi.mock("@/api/appProtection", () => ({ protectionApi: api }));
vi.mock("@/api/backups", () => ({ backupsApi: api }));
vi.mock("@/lib/appJobs/appEvents", () => ({ noteStarted: vi.fn() }));
vi.mock("@/lib/appJobs/useAppEvents", () => ({ useAppEvents: () => ({ jobs: new Map() }) }));

const snapshot = "ab".repeat(32);
const point = {
  planId: 12, version: "1.0", snapshot, configuration: "ff".repeat(32),
  images: ["web · nginx@sha256:123"], createdAt: "2026-10-10T12:34:56Z", skipped: [],
};
const data: AppProtectionDto = {
  plans: [{ id: 12, name: "Nightly" }], required: false, planId: null, included: ["/DATA/AppData/web"],
  skipped: [], points: [point], canRestoreLatest: true,
};

function open(alter: Partial<AppProtectionDto> = {}) {
  api.get.mockResolvedValue({ ...data, ...alter });
  render(<ProtectionPage appId="web" busy={false} refresh="1" onClose={() => {}} />);
}

const button = (name: string) => screen.getByRole("button", { name });
afterEach(() => vi.resetAllMocks());

describe("Update protection", () => {
  it("previews coverage and saves a required plan independently of the other app settings", async () => {
    open({ skipped: ["/Media"], canRestoreLatest: false });
    const select = await screen.findByRole("combobox");
    expect(screen.getByText("/DATA/AppData/web")).toBeTruthy();
    expect(screen.getByText("/Media")).toBeTruthy();
    expect((button("Save") as HTMLButtonElement).disabled).toBe(true);
    api.get.mockResolvedValue({ ...data, required: true, planId: 12 });
    fireEvent.change(select, { target: { value: "12" } });
    fireEvent.click(button("Save"));
    expect(api.save).toHaveBeenCalledWith("web", { required: true, planId: 12 });
    expect(await screen.findByText("Settings saved")).toBeTruthy();
  });

  it("warns about a deleted plan without silently switching the policy off", async () => {
    open({ required: true, plans: [] });
    expect((await screen.findByRole("alert")).textContent).toMatch(/Updates are blocked/);
    expect(api.save).not.toHaveBeenCalled();
    api.get.mockResolvedValue(data);
    fireEvent.change(screen.getByRole("combobox"), { target: { value: "off" } });
    fireEvent.click(button("Save"));
    expect(await screen.findByText("Settings saved")).toBeTruthy();
    expect(api.save).toHaveBeenCalledWith("web", { required: false, planId: null });
  });

  it("only offers a separate folder for an unverified snapshot", async () => {
    open({ canRestoreLatest: false, points: [{ ...point, skipped: ["/Archive"] }] });
    expect(await screen.findByText("/Archive")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Restore app and data" })).toBeNull();
    fireEvent.click(button("Recover into Files"));
    expect(api.restore).not.toHaveBeenCalled();
    api.restore.mockResolvedValue({ folder: "/Files/restored" });
    fireEvent.click(button("Create separate copy"));
    expect(api.restore).toHaveBeenCalledWith(12, snapshot, "folder");
    expect(await screen.findByText("/Files/restored")).toBeTruthy();
    expect(api.recover).not.toHaveBeenCalled();
  });

  it("confirms the reviewed point explicitly before replacing app data", async () => {
    open();
    fireEvent.click(await screen.findByRole("button", { name: "Restore app and data" }));
    expect(api.recover).not.toHaveBeenCalled();
    api.recover.mockResolvedValue({ jobId: 7, appId: "web" });
    fireEvent.click(button("Replace app and data"));
    await waitFor(() => expect(api.recover).toHaveBeenCalledWith("web", { planId: 12, snapshot, confirmed: true }));
  });
});
