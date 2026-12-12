// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { InstallPreviewDto } from "@/api/appJobs";
import { t } from "@/i18n";
import { InstallDialog } from "./InstallDialog";

const api = vi.hoisted(() => ({ plan: vi.fn(), install: vi.fn(), installCost: vi.fn() }));
const noteStarted = vi.hoisted(() => vi.fn());
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));
vi.mock("@/lib/appJobs/appEvents", () => ({ noteStarted }));

const plan: InstallPreviewDto = {
  appId: "notes", name: "Notes", supported: true, installed: false, ports: [], env: [], notes: null, webPort: null,
  permissions: {
    hostNetwork: false, privileged: false, hostProcesses: false, dockerSocket: false, devices: [],
    capabilities: [], sharedFolders: [], systemPaths: [], securityOptions: [], elevated: false,
  },
};

function installDialog() {
  const onOpenChange = vi.fn();
  const onStarted = vi.fn();
  render(<InstallDialog storeId="notes" name="Notes" open onOpenChange={onOpenChange} onStarted={onStarted} />);
  return { onOpenChange, onStarted };
}

beforeEach(() => {
  api.plan.mockResolvedValue(plan);
  api.installCost.mockResolvedValue({ arch: "arm64", freeBytes: null, cachedBytes: null, downloadBytes: null });
  api.install.mockResolvedValue({ jobId: 8, appId: "notes" });
});
afterEach(() => { cleanup(); vi.clearAllMocks(); });

describe("installation mode", () => {
  it("queues the same job in the background and closes the sheet without opening the log", async () => {
    const { onStarted, onOpenChange } = installDialog();
    fireEvent.click(await screen.findByRole("button", { name: t("apps.store.install.background") }));
    await waitFor(() => expect(onOpenChange).toHaveBeenCalledWith(false));
    expect(api.install).toHaveBeenCalledWith({ storeId: "notes", ports: {}, env: [] });
    expect(noteStarted).toHaveBeenCalledWith(expect.objectContaining({ id: 8, appName: "Notes", phase: "queued" }));
    expect(onStarted).not.toHaveBeenCalled();
  });

  it("opens the live log for a foreground install", async () => {
    const { onStarted } = installDialog();
    fireEvent.click(await screen.findByRole("button", { name: t("apps.store.install.confirm") }));
    await waitFor(() => expect(onStarted).toHaveBeenCalledWith(8));
    expect(noteStarted).toHaveBeenCalledTimes(1);
  });

  it("requires the same explicit permission consent for either choice", async () => {
    const permissions = { ...plan.permissions, elevated: true, privileged: true };
    api.plan.mockResolvedValue({ ...plan, permissions });
    installDialog();
    const background = await screen.findByRole("button", { name: t("apps.store.install.background") });
    expect(background.hasAttribute("disabled")).toBe(true);
    expect(screen.getByRole("button", { name: t("apps.store.install.confirm") }).hasAttribute("disabled")).toBe(true);
    fireEvent.click(screen.getByRole("switch"));
    fireEvent.click(background);
    await waitFor(() => expect(api.install).toHaveBeenCalledWith(expect.objectContaining({ approved: permissions })));
  });

  it("keeps the plan available to correct a rejected background request", async () => {
    api.install.mockRejectedValueOnce(new Error("Offline"));
    const { onOpenChange } = installDialog();
    fireEvent.click(await screen.findByRole("button", { name: t("apps.store.install.background") }));
    expect((await screen.findByRole("alert")).textContent).toBe(t("apps.store.install.failed"));
    expect(onOpenChange).not.toHaveBeenCalled();
    expect(noteStarted).not.toHaveBeenCalled();
  });
});
