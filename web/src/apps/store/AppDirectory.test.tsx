// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { storeApi, type AppDto, type StoreAppDto } from "@/api/apps";
import { jobsApi } from "@/api/appJobs";
import { t } from "@/i18n";
import { AppDetail } from "./AppDetail";
import { AppDirectory } from "./AppDirectory";
import { AppGrid } from "./AppTile";
import { directoryApps, projectFor } from "./directoryApps";
import { DiscoverPage } from "./DiscoverPage";
import { InstalledContext } from "./installed";
import { SELECTION } from "./selection";

const started = vi.hoisted(() => vi.fn());
vi.mock("@/lib/appJobs/appEvents", () => ({ noteStarted: started, snapshot: () => ({ jobs: new Map() }), subscribe: () => () => {} }));
vi.mock("@/lib/appJobs/useAppsOverview", () => ({ useAppsOverview: () => ({ data: { dockerAvailable: true } }) }));
vi.mock(import("@/lib/serverUrl/serverAddresses"), async (original) => ({ ...await original(), useServerAddresses: () => ({ server: null, gateway: null }) }));

const recipe: StoreAppDto = {
  id: "laros--navidrome", name: "Navidrome", storeId: SELECTION, category: "Media", developer: "Publisher",
  tagline: "Your jukebox", version: "1.2.3", thumbnail: "/one.webp", icon: "/music.png", webPort: 4533,
  updatedAt: null, architectures: ["arm64"], runsHere: true, systemAccess: false, description: "Library description",
  screenshots: ["/one.webp", "/two.webp"], author: "Catalog editor", releaseNotes: "", mainService: "music",
  webPath: "/", compose: "",
};
const view = { kind: "directory", category: "", query: "" } as const;
const community = { ...recipe, storeId: "other" };
const featured = { ...recipe, id: "laros--excalidraw", name: "Excalidraw" };

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

describe("More apps", () => {
  it("joins once by reserved source and id, never by display name or a release tag", () => {
    const data = directoryApps([featured, recipe, recipe, community], "MÚsiC", "media");
    expect(data.groups).toEqual([["media", [recipe]]]);
    expect(data.count).toBe(1);
    expect(projectFor(community)).toBeUndefined();
    expect(directoryApps([recipe], "", "photos").groups).toEqual([]);
    expect(directoryApps([community], "", "").count).toBe(0);
  });

  it("keeps the editorial shelf short even if the server includes the entire catalog", () => {
    const navigate = vi.fn();
    const home = { featured: [recipe, featured], recommended: [], recentlyUpdated: [], categories: [], appCount: 2, fetchedAt: null };
    render(<DiscoverPage home={home} counts={{ installed: 0, updates: 0 }} onOpenApp={vi.fn()} onNavigate={navigate} showCategories={false} onRefreshed={vi.fn()} />);
    expect(screen.queryByText(recipe.name)).toBeNull();
    expect(screen.getByText(featured.name)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("apps.store.directory") }));
    expect(navigate).toHaveBeenCalledWith(view);
  });

  it("loads only the local catalog, keeps setup guides, and does not query the API per keystroke", async () => {
    const apps = vi.spyOn(storeApi, "apps").mockResolvedValue([recipe, { ...recipe, id: "laros--immich", name: "Immich" }]);
    const next = vi.fn();
    const onOpenApp = vi.fn();
    const ui = render(<AppDirectory view={view} onNavigate={next} onOpenApp={onOpenApp} />);
    expect(await screen.findByRole("button", { name: t("devices.phone.title") })).toBeTruthy();
    expect(apps).toHaveBeenCalledWith({ source: SELECTION, arch: "all" });
    const query = "nAvIdRoMe";
    fireEvent.change(screen.getByPlaceholderText(t("apps.store.directory.search")), { target: { value: query } });
    expect(next).toHaveBeenCalledWith({ ...view, query });
    ui.rerender(<AppDirectory view={{ ...view, query }} onNavigate={next} onOpenApp={onOpenApp} />);
    expect(screen.queryByText("Immich")).toBeNull();
    expect(screen.getByText(t("apps.store.directory.results", { shown: 1, count: 2 }))).toBeTruthy();
    fireEvent.click(screen.getByText(recipe.name));
    expect(onOpenApp).toHaveBeenCalledWith(recipe.id);
    expect(apps).toHaveBeenCalledTimes(1);
    ui.rerender(<AppDirectory view={{ ...view, query: "no match" }} onNavigate={next} onOpenApp={onOpenApp} />);
    expect(screen.getByRole("status").textContent).toBe(t("apps.store.noResults"));
  });

  it("uses the shared install flow and live recipe id, even when a preview fails", async () => {
    vi.spyOn(storeApi, "apps").mockResolvedValue([recipe]);
    const plan = vi.spyOn(jobsApi, "plan").mockResolvedValue({
      appId: recipe.id, name: recipe.name, supported: true, installed: false, ports: [], env: [], notes: null, webPort: recipe.webPort,
      permissions: {
        hostNetwork: false, privileged: false, hostProcesses: false, dockerSocket: false, devices: [],
        capabilities: [], sharedFolders: [], systemPaths: [], securityOptions: [], elevated: false,
      },
    });
    vi.spyOn(jobsApi, "installCost").mockResolvedValue({ arch: "arm64", freeBytes: null, cachedBytes: null, downloadBytes: null });
    const install = vi.spyOn(jobsApi, "install").mockResolvedValue({ appId: recipe.id, jobId: 9 });
    const { container } = render(<AppDirectory view={view} onNavigate={vi.fn()} onOpenApp={vi.fn()} />);
    expect(await screen.findByText(recipe.tagline)).toBeTruthy();
    expect(screen.getByText(t("apps.store.by", { developer: recipe.developer }))).toBeTruthy();
    expect(screen.getByText(/1\.2\.3/)).toBeTruthy();
    expect(plan).not.toHaveBeenCalled();
    const preview = container.querySelector('img[src="/one.webp"]');
    if (!preview) throw new Error("No preview");
    fireEvent.error(preview);
    expect(container.querySelector('img[src="/one.webp"]')).toBeNull();
    expect(container.querySelector('img[src="/music.png"]')).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("apps.store.get") }));
    const background = await screen.findByRole("button", { name: t("apps.store.install.background") });
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByRole("button", { name: t("apps.store.install.confirm") })).toBeTruthy();
    fireEvent.click(background);
    expect(plan).toHaveBeenCalledWith(recipe.id);
    await waitFor(() => expect(started).toHaveBeenCalledWith(expect.objectContaining({ appId: recipe.id, phase: "queued" })));
    expect(install).toHaveBeenCalledWith({ storeId: recipe.id, ports: {}, env: [] });
  });

  it("changes Install into Open when the shared installed map publishes the completed install", () => {
    const installed: AppDto = {
      id: recipe.id, name: recipe.name, icon: null, customName: false, customIcon: false, openInWindow: false, webPort: 4533, publicHost: null, webPath: "/",
      webScheme: "http", source: { kind: "store", storeId: recipe.id }, version: recipe.version, installedAt: "",
      status: "running", presence: "running", progress: null, containers: [],
    };
    const grid = <AppGrid apps={[recipe]} onOpen={vi.fn()} />;
    const ui = render(<InstalledContext.Provider value={new Map()}>{grid}</InstalledContext.Provider>);
    expect(screen.getByRole("button", { name: t("apps.store.get") })).toBeTruthy();
    ui.rerender(<InstalledContext.Provider value={new Map([[recipe.id, installed]])}>{grid}</InstalledContext.Provider>);
    expect(screen.getByRole("button", { name: t("apps.store.open") })).toBeTruthy();
    expect(screen.queryByRole("button", { name: t("apps.store.get") })).toBeNull();
  });

  it("shows unsupported architectures without offering installation in the regular grid", () => {
    render(<AppGrid apps={[{ ...recipe, runsHere: false }]} onOpen={vi.fn()} />);
    expect(screen.getByRole("button", { name: t("apps.store.otherArch") }).hasAttribute("disabled")).toBe(true);
    expect(screen.queryByRole("button", { name: t("apps.store.get") })).toBeNull();
  });

  it("shows a full product page with gallery and actual publisher links", async () => {
    vi.spyOn(storeApi, "apps").mockResolvedValue([]);
    vi.spyOn(storeApi, "app").mockResolvedValue(recipe);
    render(<AppDetail id={recipe.id} onOpenApp={vi.fn()} />);
    const latest = await screen.findByRole("link", { name: t("apps.store.directory.latest") });
    expect(latest.getAttribute("href")).toBe("https://github.com/navidrome/navidrome/releases/latest");
    expect(screen.getByText(recipe.description)).toBeTruthy();
    expect(screen.getAllByRole("img")).toHaveLength(2);
    expect(screen.getByRole("button", { name: t("apps.store.get") })).toBeTruthy();
  });
});
