// Fake Store and Apps backend for `VITE_MOCK=1`. Made-up apps with made-up texts; icons are
// drawn by the UI from the category when `icon` is empty.

import type { AppDto } from "./generated/AppDto";
import type { AppsOverviewDto } from "./generated/AppsOverviewDto";
import type { ContainerDto } from "./generated/ContainerDto";
import type { LogLineDto } from "./generated/LogLineDto";
import type { StoreAppDto } from "./generated/StoreAppDto";
import type { StoreAppSummaryDto } from "./generated/StoreAppSummaryDto";
import type { StoreCategoryDto } from "./generated/StoreCategoryDto";
import type { StoreHomeDto } from "./generated/StoreHomeDto";
import { extraAddressApps, mockAddressScenario } from "./mocks/appAddressScenario";
import { mockDisplayAddress, mockTunnelOverview } from "./mocks/appAddresses";
import { mockUsage, mockUsageEntries } from "./mockAppsUsage";
import { mockInstalled, mockJobsNow, mockRemoved } from "./mockJobs";
import { SEEDS, type Seed } from "./mocks/storeSeeds";
import { withPresence, presenceOverview } from "./mocks/presence";
import { mockNamed } from "./mockSettings";

const CATEGORY_ICONS: Record<string, string> = {
  Media: "play-circle-outline",
  Productivity: "toolbox-outline",
  Home: "home-automation",
  Networking: "lan",
  AI: "chat-processing-outline",
  Finance: "currency-usd",
};

// "tunnel" is made for x86 only, so the "Other processors" filter has something to show; a few
// apps ask for system access and a few come from an added store, for the Filters menu.
const SYSTEM_ACCESS = new Set(["dns-shield", "home-brain", "tunnel"]);
const ADDED_STORE = new Set(["chat-local", "notes-hub"]);

function summary([id, name, category, tagline, webPort]: Seed, index: number): StoreAppSummaryDto {
  const x86Only = id === "tunnel";
  const updatedAt = `2026-${String(12 - (index % 4)).padStart(2, "0")}-${String(1 + ((index * 7) % 28)).padStart(2, "0")}`;
  const storeId = ADDED_STORE.has(id) ? "bigbear" : "casaos";
  return { id, storeId, name, tagline, category, developer: `${name} Team`, icon: "", thumbnail: null, architectures: x86Only ? ["amd64"] : ["amd64", "arm64"], version: "1.4.2", webPort, updatedAt, runsHere: !x86Only, systemAccess: SYSTEM_ACCESS.has(id) };
}

const APPS = SEEDS.map(summary);

/** Made-up screenshots: soft gradient cards drawn as inline SVG, so the gallery has something to show. */
const SHOTS = [
  ["#5b8def", "#a78bfa"],
  ["#f472b6", "#fb923c"],
  ["#34d399", "#22d3ee"],
].map(([a, b]) =>
  `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 1000"><defs><linearGradient id="g" x2="1" y2="1"><stop offset="0" stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient></defs><rect width="1600" height="1000" fill="url(#g)"/><rect x="80" y="80" width="1440" height="840" rx="36" fill="#fff" fill-opacity=".85"/><rect x="140" y="150" width="520" height="40" rx="20" fill="${a}"/><rect x="140" y="240" width="1320" height="300" rx="24" fill="${b}" fill-opacity=".35"/><rect x="140" y="590" width="400" height="260" rx="24" fill="${a}" fill-opacity=".3"/><rect x="600" y="590" width="400" height="260" rx="24" fill="${b}" fill-opacity=".3"/><rect x="1060" y="590" width="400" height="260" rx="24" fill="${a}" fill-opacity=".3"/></svg>`,
  )}`,
);

/** One app per category on the shelf, so the featured cards do not all share one colour. */
const FEATURED = ["photo-vault", "home-brain", "chat-local", "notes-hub"];

function categories(): StoreCategoryDto[] {
  return Object.entries(CATEGORY_ICONS).map(([name, icon]) => ({ name, icon, count: APPS.filter((a) => a.category === name).length }));
}

function detail(app: StoreAppSummaryDto): StoreAppDto {
  return {
    ...app,
    description: `${app.name} is a sample app used while developing the store screens.\n\nIt shows how a long description wraps, how paragraphs are kept, and how the page scrolls on a phone.`,
    releaseNotes: "- Faster start\n- Fixes for the web page on small screens",
    author: "Sample Store",
    screenshots: app.category === "Media" || app.category === "Home" ? SHOTS : [],
    mainService: app.id,
    webPath: "/",
    compose: `services:\n  ${app.id}:\n    image: example/${app.id}:1.4.2\n`,
  };
}

type BaseApp = Omit<AppDto, "customName" | "customIcon" | "presence" | "progress">;

const overview = (): AppsOverviewDto => ({
  dockerAvailable: true,
  apps: ([
    { id: "movie-night", name: "Movie Night", icon: null, openInWindow: false, webPort: 8096, publicHost: null, webPath: "/", webScheme: "http", source: { kind: "store", storeId: "movie-night" }, version: "1.4.2", installedAt: "2026-12-01T10:00:00Z", status: "running", containers: [container("movie-night", "running", 8096)] },
    { id: "dns-shield", name: "DNS Shield", icon: null, openInWindow: false, webPort: 3000, publicHost: null, webPath: "/admin", webScheme: "http", source: { kind: "store", storeId: "dns-shield" }, version: "2.1.0", installedAt: "2026-12-02T10:00:00Z", status: "stopped", containers: [container("dns-shield", "exited", 3000)] },
    { id: "home-brain", name: "Home Brain", icon: null, openInWindow: false, webPort: 8123, publicHost: null, webPath: "/", webScheme: "http", source: { kind: "imported", from: "homeio" }, version: null, installedAt: "2026-12-03T10:00:00Z", status: "partial", containers: [container("home-brain", "running", 8123), container("home-brain-db", "exited", null)] },
    ...extraAddressApps.map(({ id, name, port }): BaseApp => ({
      id, name, webPort: port, icon: null, publicHost: null, openInWindow: false, webPath: "/", webScheme: "http",
      source: { kind: "custom" }, version: null, installedAt: "2026-12-03T10:00:00Z", status: "running",
      containers: [container(id, "running", port)],
    })),
  ] satisfies BaseApp[]).map((app) => withPresence(mockNamed(mockAddressScenario && app.id === "home-brain"
    ? { ...app, webScheme: "https" } : app), mockJobsNow())),
  otherContainers: [container("portainer", "running", 9000)],
});

/** Adds the apps the fake job backend installed, so the Store flips to "Open". */
function withMockInstalls(data: AppsOverviewDto): AppsOverviewDto {
  const extra = [...mockInstalled]
    .filter((id) => !data.apps.some((a) => a.id === id))
    .map((id) => withPresence({ ...data.apps[0], id, name: APPS.find((a) => a.id === id)?.name ?? id, source: { kind: "store", storeId: id }, version: "1.4.2", status: "running" } as AppDto, mockJobsNow()));
  return { ...data, apps: [...data.apps, ...extra].filter((a) => !mockRemoved.has(a.id) || mockInstalled.has(a.id)) };
}

/** Installed apps seen by both Apps and the address settings fixture. */
export function mockAddressInventory(): AppDto[] {
  return withMockInstalls(overview()).apps;
}

function container(name: string, state: "running" | "exited", port: number | null): ContainerDto {
  return { id: `${name}-0123456789ab`, name, project: null, service: name, image: `example/${name}:latest`, state, status: state === "running" ? "Up 2 hours" : "Exited (0) 5 minutes ago", ports: port ? [{ hostPort: port, containerPort: port, protocol: "tcp" }] : [] };
}

const logs = (): LogLineDto[] =>
  Array.from({ length: 40 }, (_, i) => {
    const level = i % 9 === 8 ? "ERROR" : i % 7 === 3 ? "WARN" : i % 11 === 5 ? "DEBUG" : "INFO";
    const text = level === "ERROR" ? "upstream timed out after 30 s" : level === "WARN" ? "slow request, retrying" : `request ${i} served in ${(i * 7) % 90} ms`;
    return { service: "main", source: level === "ERROR" ? "stderr" : "stdout", text: `2026-12-10 10:${String(i).padStart(2, "0")}:00 ${level} ${text}` };
  });

/** Most recently updated first. */
const byUpdate = <T extends { updatedAt: string | null }>(apps: readonly T[]): T[] =>
  [...apps].sort((a, b) => (b.updatedAt ?? "").localeCompare(a.updatedAt ?? ""));

/** Answers Store and Apps paths, or `null` for anything else. */
export function appsMockRoute(method: string, url: URL): unknown {
  const path = url.pathname;
  if (path === "/api/v1/store") {
    const recentlyUpdated = byUpdate(APPS.filter((a) => a.runsHere && a.updatedAt)).slice(0, 12);
    const home: StoreHomeDto = { featured: APPS.filter((a) => FEATURED.includes(a.id)), recommended: APPS.slice(3, 9).filter((a) => a.runsHere), recentlyUpdated, categories: categories(), appCount: APPS.length, fetchedAt: "2026-12-10T08:00:00Z" };
    return home;
  }
  if (path === "/api/v1/store/categories") return categories();
  if (path === "/api/v1/store/refresh" && method === "POST") return { changed: false, appCount: APPS.length, fetchedAt: "2026-12-10T08:00:00Z" };
  if (path === "/api/v1/store/apps") {
    const category = url.searchParams.get("category")?.toLowerCase();
    const q = url.searchParams.get("q")?.toLowerCase() ?? "";
    const everyArch = url.searchParams.get("arch") === "all";
    const source = url.searchParams.get("source");
    const safe = url.searchParams.get("access") === "none";
    const found = APPS.filter((a) => (everyArch || a.runsHere) && (!category || a.category.toLowerCase() === category) && (!source || a.storeId === source) && !(safe && a.systemAccess) && (a.name + a.tagline).toLowerCase().includes(q));
    return url.searchParams.get("sort") === "updated" ? byUpdate(found) : found;
  }
  const storeApp = path.match(/^\/api\/v1\/store\/apps\/([^/]+)$/);
  if (storeApp) {
    const app = APPS.find((a) => a.id === storeApp[1]);
    return app ? detail(app) : undefined;
  }
  if (path === "/api/v1/apps") {
    const inventory = mockTunnelOverview(withMockInstalls(overview()));
    const id = url.searchParams.get("id");
    if (!id) return inventory;
    const app = inventory.apps.find((candidate) => candidate.id === id);
    const displayAddress = app && url.searchParams.get("address") === "true" ? mockDisplayAddress(app) : undefined;
    return { ...inventory, apps: app ? [{ ...app, displayAddress }] : [], otherContainers: [] };
  }
  if (path === "/api/v1/apps/presence") return presenceOverview(withMockInstalls(overview()), mockJobsNow());
  if (path === "/api/v1/apps/usage") return mockUsageEntries(withMockInstalls(overview()).apps);
  if (/^\/api\/v1\/apps\/[^/]+\/stats$/.test(path)) return mockUsage(2);
  if (/^\/api\/v1\/apps\/[^/]+\/frame$/.test(path)) return { port: null };
  if (/^\/api\/v1\/apps\/[^/]+\/framing$/.test(path)) return { framing: path.includes("dns-shield") ? "blocked" : "allowed" };
  if (/^\/api\/v1\/apps\/[^/]+\/logs$/.test(path)) return logs();
  if (method === "POST" && /^\/api\/v1\/apps\/[^/]+\/(start|stop|restart)$/.test(path)) return null;
  return undefined;
}
