// @vitest-environment happy-dom
import { render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { appsApi } from "@/api/apps";
import { disksApi } from "@/api/disks";
import { powerApi } from "@/api/power";
import { tailscaleApi } from "@/api/remoteAccess";
import { updatesApi } from "@/api/updates";
import type { AppIconEntry } from "../../../common/presence/useAppIcons";
import { WidgetView } from "../../../handheld/home/WidgetView";
import { type HomeWidget, type WidgetKind, newWidget } from "../../../handheld/home/widgetModel";

const icons = vi.hoisted(() => ({ list: [] as AppIconEntry[] | null }));
vi.mock("../../../common/presence/useAppIcons", async (real) => ({
  ...(await real<object>()),
  useAppIcons: () => icons.list,
}));

const app = (id: string, presence: "running" | "stopped" | "error"): AppIconEntry => ({
  appId: id,
  app: { id, name: id.toUpperCase(), icon: null, presence, progress: null } as AppIconEntry["app"],
  live: null,
});
const draw = (kind: WidgetKind, patch: Partial<HomeWidget> = {}) => render(<WidgetView widget={{ ...newWidget(kind, kind), ...patch }} metrics={null} summary={null} />);

afterEach(() => {
  vi.restoreAllMocks();
  icons.list = [];
});

describe("server widgets", () => {
  it("app: asks to pick one, then shows its state and usage", async () => {
    const { unmount } = draw("app");
    expect(screen.getByText("Choose an app in Customize.")).toBeTruthy();
    unmount();
    icons.list = [app("jellyfin", "running")];
    vi.spyOn(appsApi, "stats").mockResolvedValue({ cpuPercent: 12, memoryBytes: 512 * 1024 ** 2, network: null, containers: [] });
    draw("app", { app: "jellyfin" });
    expect(screen.getByRole("region", { name: "JELLYFIN" })).toBeTruthy();
    expect(screen.getByText("Running")).toBeTruthy();
    expect(await screen.findByText("512 MB")).toBeTruthy();
  });

  it("app: shows the pending install on its icon without requesting stats for an uninstalled app", () => {
    const stats = vi.spyOn(appsApi, "stats");
    icons.list = [{ appId: "notes", app: null, live: {
      appId: "notes", appName: "Notes", appIcon: null, presence: "installing", progress: 0.45,
      ghost: true, jobId: 1, jobKind: "install", jobPhase: "pulling",
    } }];
    draw("app", { app: "notes", size: "small" });
    expect(screen.getByRole("progressbar", { name: "Installing" }).getAttribute("aria-valuenow")).toBe("45");
    expect(stats).not.toHaveBeenCalled();
  });

  it("apps: counts by state and lists trouble first", () => {
    icons.list = [app("a", "running"), app("b", "stopped"), app("c", "error")];
    draw("apps", { size: "wide" });
    expect(screen.getByText("Running: 1")).toBeTruthy();
    expect(screen.getByText("With problems: 1")).toBeTruthy();
    expect(screen.getAllByRole("listitem")[0]?.textContent).toContain("C");
  });

  it("disks: worst health and each disk", async () => {
    vi.spyOn(disksApi, "list").mockResolvedValue({
      checkedAt: null,
      disks: [{ name: "sda", model: "SSD", serial: null, sizeBytes: 1024 ** 4, transport: "usb", rotational: false, removable: false, system: true, partitions: [], health: { status: "warning", temperatureCelsius: 41, powerOnHours: 9, attributes: [], issues: [] } }],
    });
    draw("disks", { size: "wide" });
    expect(await screen.findByText("Warning")).toBeTruthy();
    expect(screen.getByText("SSD")).toBeTruthy();
  });

  it("updates: says when a new version is out", async () => {
    vi.spyOn(updatesApi, "status").mockResolvedValue({
      enabled: true, currentVersion: "0.1.0", channel: "stable", latest: { version: "0.2.0", publishedAt: null, notesUrl: "https://x", notes: "" },
      updateAvailable: true, autoInstall: false, lastCheckedAt: null, state: "idle", progress: null, errorCode: null, retryAt: null,
    });
    draw("updates");
    expect(await screen.findByText("LarOS 0.2.0 is available")).toBeTruthy();
    expect(screen.getByText("Running 0.1.0")).toBeTruthy();
  });

  it("remote: Tailscale state and online devices", async () => {
    vi.spyOn(tailscaleApi, "status").mockResolvedValue({
      state: "running", authUrl: null, hostname: "lar", dnsName: "lar.tail.ts.net", ips: [], tailnet: "t", httpsEnabled: true,
      peers: [{ name: "phone", dnsName: "p", os: "iOS", online: true, ips: [] }, { name: "mac", dnsName: "m", os: "macOS", online: false, ips: [] }],
    });
    draw("remote", { size: "wide" });
    expect(await screen.findByText("Connected")).toBeTruthy();
    expect(screen.getByText("1 of 2 devices online")).toBeTruthy();
  });

  it("power: watts and where they come from", async () => {
    vi.spyOn(powerApi, "now").mockResolvedValue({ watts: 4.25, source: "piPmic", includesPeripherals: false, measuredAt: "2026-12-11T00:00:00Z" });
    draw("power");
    await waitFor(() => expect(screen.getByText("4.3")).toBeTruthy());
    expect(screen.getByText("Measured now")).toBeTruthy();
  });
});
