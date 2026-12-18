// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AppSettingsDto } from "@/api/appJobs";
import { webAccessUrl, webPortFor } from "./accessAddress";
import { WebAccess } from "./WebAccess";

const app = { id: "photos", webPort: 8080, webScheme: "https" as const, webPath: "/photos" };
const port = { service: "web", hostPort: 8080, containerPort: 80, protocol: "tcp" as const };
const settings: AppSettingsDto = {
  autoUpdate: false, openInWindow: false, restart: "file", memoryMib: null, readOnly: [], network: "default", gpu: "none", imagePolicy: "follow", imageTags: [],
  binds: [], displayName: null, iconUrl: null, env: [], volumes: [], labels: [], services: ["web"], notes: null, fileServices: [],
  filePorts: [port], ports: [{ ...port, hostPort: 9090 }],
};

afterEach(() => vi.unstubAllGlobals());

describe("web access", () => {
  it("opens and copies the declared HTTP(S) path through the overridden server port", async () => {
    vi.stubGlobal("location", { hostname: "pi.local" });
    const writeText = vi.fn().mockResolvedValue(undefined);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    render(<WebAccess app={app} settings={settings} />);
    const url = "https://pi.local:9090/photos";
    const link = screen.getByRole("link", { name: url });
    expect(link.getAttribute("href")).toBe(url);
    expect(link.getAttribute("rel")).toBe("noopener noreferrer");
    fireEvent.click(screen.getByRole("button", { name: "Copy address" }));
    expect(writeText).toHaveBeenCalledWith(url);
    expect(await screen.findByText("Address copied")).toBeTruthy();
  });

  it("offers manual copying on an insecure LAN origin", async () => {
    vi.stubGlobal("location", { hostname: "192.168.1.8" });
    vi.stubGlobal("navigator", {});
    render(<WebAccess app={{ ...app, webScheme: "http" }} settings={settings} />);
    fireEvent.click(screen.getByRole("button", { name: "Copy address" }));
    expect(await screen.findByText(/copy it manually/)).toBeTruthy();
  });

  it("never guesses a page from another port or exposes a sensitive URL", () => {
    render(<WebAccess app={{ ...app, webPort: null }} settings={settings} />);
    expect(screen.queryByRole("link")).toBeNull();
    expect(screen.getByText("No web address configured.")).toBeTruthy();
    for (const webPath of ["/?token=private", "/#private", "//example.com", "/user:pass@host"]) {
      expect(webAccessUrl({ ...app, webPath }, settings)).toBeNull();
    }
    expect(webAccessUrl({ ...app, webPort: 0 }, settings)).toBeNull();
  });

  it("matches only a unique TCP host port and never links to an unpublished translation", () => {
    const other = { ...port, service: "db", hostPort: 9091 };
    const udp = { ...port, protocol: "udp" as const };
    expect(webPortFor(8080, { ...settings, ports: [other, udp] })).toBe(8080);
    expect(webPortFor(8080, { ...settings, filePorts: [port, udp] })).toBe(9090);
    expect(webPortFor(8080, { ...settings, filePorts: [port, port] })).toBeNull();
    expect(webPortFor(8080, { ...settings, network: "host" })).toBeNull();
    expect(webPortFor(8080, { ...settings, filePorts: [], network: "host" })).toBe(8080);
  });
});
