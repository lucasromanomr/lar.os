// @vitest-environment happy-dom
import type { MouseEvent } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AppDto } from "@/api/apps";
import * as overviewModule from "@/lib/appJobs/useAppsOverview";
import type { Link } from "@/api/links";
import { setCurrentUser } from "@/auth/currentUser";
import { requestOpenApp } from "@/apps/openRequests";
import { resetWebWindows, webTarget } from "@/apps/web/webWindows";
import { linkCommands } from "../search/appCommands";
import { linkOpening, rememberOpening, resetOpenings } from "./linkOpening";
import { followLink, linkAddress, openLink } from "./openLink";

vi.mock("@/apps/openRequests", () => ({ requestOpenApp: vi.fn() }));
const link: Link = { id: 3, title: "Reader", url: "https://reader.test/book?token=example", icon: "glyph", iconUrl: null, createdAt: "2026-10-01" };

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
  localStorage.clear();
  resetOpenings();
  resetWebWindows();
  setCurrentUser(null);
});

describe("shortcut destinations", () => {
  it("keeps tabs as the default and remembers the device choice per account and shortcut", () => {
    const open = vi.spyOn(window, "open").mockReturnValue(null);
    setCurrentUser({ username: "one", role: "admin" });
    openLink(link);
    expect(open).toHaveBeenCalledWith(link.url, "_blank", "noopener,noreferrer");
    rememberOpening(link, "browser");
    resetOpenings();
    expect(localStorage.getItem(localStorage.key(0)!)).toBe("browser");
    expect(localStorage.key(0)).not.toContain("token");
    expect(linkOpening({ ...link, createdAt: "later" })).toBe("tab");
    linkCommands([link])[0]?.run();
    expect(open).toHaveBeenLastCalledWith(link.url, "_blank", expect.stringContaining("popup,noopener,noreferrer"));
    setCurrentUser({ username: "two", role: "member" });
    expect(linkOpening(link)).toBe("tab");
    setCurrentUser({ username: "one", role: "admin" });
    expect(linkOpening(link)).toBe("browser");
    rememberOpening(link, "tab");
    expect(localStorage.length).toBe(0);
  });

  it("uses a temporary choice if storage is disabled and validates every mode", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => { throw new Error("blocked"); });
    const open = vi.spyOn(window, "open").mockReturnValue(null);
    rememberOpening(link, "window");
    expect(linkOpening(link)).toBe("window");
    for (const mode of ["browser", "tab", "window"] as const) openLink({ ...link, url: "javascript:alert(0)" }, mode);
    expect(open).not.toHaveBeenCalled();
    expect(requestOpenApp).not.toHaveBeenCalled();
    openLink(link);
    expect(requestOpenApp).toHaveBeenCalledWith("web:link:3");
    expect(webTarget("web:link:3")?.url).toBe(link.url);
    expect(linkOpening(link)).toBe("window");
  });

  it("keeps modified clicks native and intercepts only a primary click using a custom choice", () => {
    const event = { button: 0, preventDefault: vi.fn() } as unknown as MouseEvent<HTMLAnchorElement>;
    followLink(event, link);
    rememberOpening(link, "window");
    followLink({ ...event, metaKey: true }, link);
    followLink({ ...event, ctrlKey: true }, link);
    followLink({ ...event, button: 1 }, link);
    expect(event.preventDefault).not.toHaveBeenCalled();
    followLink(event, link);
    expect(event.preventDefault).toHaveBeenCalledOnce();
    expect(requestOpenApp).toHaveBeenCalledWith("web:link:3");
  });
  it("redirects a saved app port to its public hostname while preserving the shortcut path", () => {
    vi.stubGlobal("location", { protocol: "https:", hostname: "laros.example.com" });
    const app = { id: "reader", webPort: 8123, webScheme: "http",
      publicHost: "reader-laros.example.com", publicAccess: "automatic" } as AppDto;
    const tunnel: NonNullable<ReturnType<typeof overviewModule.currentAppsOverview>> = { apps: [app], dockerAvailable: true, otherContainers: [], throughTunnel: true };
    vi.spyOn(overviewModule, "currentAppsOverview").mockReturnValue(tunnel);
    const local = { ...link, url: "http://127.0.0.1:8123/books?q=1#chapter" };
    expect(linkAddress(local)).toBe("https://reader-laros.example.com/books?q=1#chapter");
    openLink(local, "window");
    expect(webTarget("web:link:3")?.publicFrame).toBe("automatic");
  });

  it("does not navigate to a tunnel port when the app has no public hostname", () => {
    vi.stubGlobal("location", { protocol: "https:", hostname: "laros.example.com" });
    const app = { id: "reader", webPort: 8123, webScheme: "http", publicHost: null, publicAccess: "unavailable" } as AppDto;
    vi.spyOn(overviewModule, "currentAppsOverview").mockReturnValue({ apps: [app], dockerAvailable: true, otherContainers: [], throughTunnel: true });
    const open = vi.spyOn(window, "open").mockReturnValue(null);
    const local = { ...link, url: "http://laros.example.com:8123/books" };
    expect(linkAddress(local)).toBeUndefined();
    openLink(local, "tab");
    expect(open).not.toHaveBeenCalled();
  });

});
