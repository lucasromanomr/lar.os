// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "@/i18n";
import { InstallDialog } from "./InstallDialog";

const api = vi.hoisted(() => ({ plan: vi.fn(), install: vi.fn(), installCost: vi.fn(), list: vi.fn() }));
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));
vi.mock("@/api/files", () => ({ filesApi: api }));
vi.mock("@/lib/appJobs/appEvents", () => ({ noteStarted: vi.fn() }));

beforeEach(() => {
  api.plan.mockResolvedValue({
    appId: "music", libraryService: "player", supported: true, installed: false, ports: [], env: [],
    permissions: { devices: [], capabilities: [], sharedFolders: [], systemPaths: [], securityOptions: [], elevated: false },
  });
  api.installCost.mockResolvedValue({ arch: "arm64", freeBytes: null, downloadBytes: null, cachedBytes: null });
  api.install.mockResolvedValue({ jobId: 4, appId: "music" });
  api.list.mockImplementation(async (path: string) => ({
    path, entries: path === "" ? [
      ...["Media", "AppData", "Users"].map((name) => ({ kind: "dir", path: name, name })),
      { kind: "file", path: "notes", name: "notes" },
    ] : [],
  }));
});
afterEach(() => { cleanup(); vi.clearAllMocks(); });

async function pick() {
  render(<InstallDialog storeId="music" name="Music" open onOpenChange={vi.fn()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Media library/ }));
  const dir = await screen.findByRole("button", { name: "Media" });
  expect(screen.queryByText("AppData")).toBeNull();
  expect(screen.queryByText("Users")).toBeNull();
  expect(screen.queryByText("notes")).toBeNull();
  const confirm = screen.getByRole("button", { name: t("apps.store.library.use") });
  expect(confirm.hasAttribute("disabled")).toBe(true);
  fireEvent.click(dir);
  await waitFor(() => expect(confirm.hasAttribute("disabled")).toBe(false));
  fireEvent.click(confirm);
  return screen.findByRole("switch", { name: t("apps.store.library.write") });
}

describe("installing with a media library", () => {
  it("grants the selected folder to the displayed service, read only by default", async () => {
    const toggle = await pick();
    expect(toggle.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(screen.getByRole("button", { name: t("apps.store.install.background") }));
    expect(api.install).toHaveBeenCalledWith(expect.objectContaining({ library: { service: "player", folder: "Media", writable: false } }));
  });

  it("allows writing only after the separate switch is enabled", async () => {
    fireEvent.click(await pick());
    expect(screen.getByText(t("apps.store.library.warning"))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("apps.store.install.confirm") }));
    expect(api.install).toHaveBeenCalledWith(expect.objectContaining({ library: { service: "player", folder: "Media", writable: true } }));
  });

  it("discards a cleared choice", async () => {
    await pick();
    fireEvent.click(screen.getByRole("button", { name: t("common.clear") }));
    fireEvent.click(screen.getByRole("button", { name: t("apps.store.install.confirm") }));
    expect(api.install).toHaveBeenCalledWith({ storeId: "music", ports: {}, env: [] });
  });
});
