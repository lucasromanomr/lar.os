// Fake Store and Apps backend for `VITE_MOCK=1`. Made-up apps with made-up texts; icons are
// drawn by the UI from the category when `icon` is empty.

import type { AppDto } from "./generated/AppDto";
import type { AppsOverviewDto } from "./generated/AppsOverviewDto";
import type { AppUsageDto } from "./generated/AppUsageDto";
import type { ContainerDto } from "./generated/ContainerDto";
import type { LogLineDto } from "./generated/LogLineDto";
import type { StoreAppDto } from "./generated/StoreAppDto";
import type { StoreAppSummaryDto } from "./generated/StoreAppSummaryDto";
import type { StoreCategoryDto } from "./generated/StoreCategoryDto";
import type { StoreHomeDto } from "./generated/StoreHomeDto";
import { mockInstalled, mockRemoved } from "./mockJobs";
import { mockNamed } from "./mockSettings";

type Seed = [id: string, name: string, category: string, tagline: string, webPort: number | null];

const SEEDS: Seed[] = [
  ["photo-vault", "Photo Vault", "Media", "Back up every photo from your phone", 2283],
  ["movie-night", "Movie Night", "Media", "Stream your films to any screen", 8096],
  ["tunes", "Tunes", "Media", "Your music library, everywhere", 4533],
  ["notes-hub", "Notes Hub", "Productivity", "Notes and to-dos that sync", 3010],
  ["doc-box", "Doc Box", "Productivity", "Scan, tag and find your papers", 8000],
  ["home-brain", "Home Brain", "Home", "Lights, sensors and routines in one place", 8123],
  ["dns-shield", "DNS Shield", "Networking", "Block ads for the whole house", 3000],
  ["tunnel", "Tunnel", "Networking", "Reach home from anywhere", null],
  ["chat-local", "Chat Local", "AI", "Run language models on your own server", 3080],
  ["pennies", "Pennies", "Finance", "Budgets without a cloud", 5006],
];

const CATEGORY_ICONS: Record<string, string> = {
  Media: "play-circle-outline",
  Productivity: "toolbox-outline",
  Home: "home-automation",
  Networking: "lan",
  AI: "chat-processing-outline",
  Finance: "currency-usd",
};

function summary([id, name, category, tagline, webPort]: Seed): StoreAppSummaryDto {
  return { id, name, tagline, category, developer: `${name} Team`, icon: "", thumbnail: null, architectures: ["amd64", "arm64"], version: "1.4.2", webPort };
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
    storeId: "casaos",
    description: `${app.name} is a sample app used while developing the store screens.\n\nIt shows how a long description wraps, how paragraphs are kept, and how the page scrolls on a phone.`,
    releaseNotes: "- Faster start\n- Fixes for the web page on small screens",
    author: "Sample Store",
    screenshots: app.category === "Media" || app.category === "Home" ? SHOTS : [],
    mainService: app.id,
    webPath: "/",
    updatedAt: "2026-11-30",
    compose: `services:\n  ${app.id}:\n    image: example/${app.id}:1.4.2\n`,
  };
}

type BaseApp = Omit<AppDto, "customName" | "customIcon">;

const overview = (): AppsOverviewDto => ({
  dockerAvailable: true,
  apps: ([
    { id: "movie-night", name: "Movie Night", icon: null, webPort: 8096, webPath: "/", webScheme: "http", source: { kind: "store", storeId: "movie-night" }, version: "1.4.2", installedAt: "2026-12-01T10:00:00Z", status: "running", containers: [container("movie-night", "running", 8096)] },
    { id: "dns-shield", name: "DNS Shield", icon: null, webPort: 3000, webPath: "/admin", webScheme: "http", source: { kind: "store", storeId: "dns-shield" }, version: "2.1.0", installedAt: "2026-12-02T10:00:00Z", status: "stopped", containers: [container("dns-shield", "exited", 3000)] },
    { id: "home-brain", name: "Home Brain", icon: null, webPort: 8123, webPath: "/", webScheme: "http", source: { kind: "imported", from: "homeio" }, version: null, installedAt: "2026-12-03T10:00:00Z", status: "partial", containers: [container("home-brain", "running", 8123), container("home-brain-db", "exited", null)] },
  ] satisfies BaseApp[]).map(mockNamed),
  otherContainers: [container("portainer", "running", 9000)],
});

/** Adds the apps the fake job backend installed, so the Store flips to "Open". */
function withMockInstalls(data: AppsOverviewDto): AppsOverviewDto {
  const extra = [...mockInstalled]
    .filter((id) => !data.apps.some((a) => a.id === id))
    .map((id) => ({ ...data.apps[0], id, name: APPS.find((a) => a.id === id)?.name ?? id, source: { kind: "store", storeId: id }, version: "1.4.2", status: "running" }) as AppDto);
  return { ...data, apps: [...data.apps, ...extra].filter((a) => !mockRemoved.has(a.id) || mockInstalled.has(a.id)) };
}

function container(name: string, state: "running" | "exited", port: number | null): ContainerDto {
  return { id: `${name}-0123456789ab`, name, project: null, service: name, image: `example/${name}:latest`, state, status: state === "running" ? "Up 2 hours" : "Exited (0) 5 minutes ago", ports: port ? [{ hostPort: port, containerPort: port, protocol: "tcp" }] : [] };
}

const usage = (): AppUsageDto => ({ cpuPercent: 3.4, memoryBytes: 412 * 1024 ** 2, containers: [{ name: "main", service: "main", cpuPercent: 3.4, memoryBytes: 412 * 1024 ** 2, memoryLimitBytes: 8 * 1024 ** 3 }] });

const logs = (): LogLineDto[] =>
  Array.from({ length: 40 }, (_, i) => {
    const level = i % 9 === 8 ? "ERROR" : i % 7 === 3 ? "WARN" : i % 11 === 5 ? "DEBUG" : "INFO";
    const text = level === "ERROR" ? "upstream timed out after 30 s" : level === "WARN" ? "slow request, retrying" : `request ${i} served in ${(i * 7) % 90} ms`;
    return { service: "main", source: level === "ERROR" ? "stderr" : "stdout", text: `2026-12-10 10:${String(i).padStart(2, "0")}:00 ${level} ${text}` };
  });

/** Answers Store and Apps paths, or `null` for anything else. */
export function appsMockRoute(method: string, url: URL): unknown {
  const path = url.pathname;
  if (path === "/api/v1/store") {
    const home: StoreHomeDto = { featured: APPS.filter((a) => FEATURED.includes(a.id)), recommended: APPS.slice(3, 9), categories: categories(), appCount: APPS.length, fetchedAt: "2026-12-10T08:00:00Z" };
    return home;
  }
  if (path === "/api/v1/store/categories") return categories();
  if (path === "/api/v1/store/refresh" && method === "POST") return { changed: false, appCount: APPS.length, fetchedAt: "2026-12-10T08:00:00Z" };
  if (path === "/api/v1/store/apps") {
    const category = url.searchParams.get("category")?.toLowerCase();
    const q = url.searchParams.get("q")?.toLowerCase() ?? "";
    return APPS.filter((a) => (!category || a.category.toLowerCase() === category) && (a.name + a.tagline).toLowerCase().includes(q));
  }
  const storeApp = path.match(/^\/api\/v1\/store\/apps\/([^/]+)$/);
  if (storeApp) {
    const app = APPS.find((a) => a.id === storeApp[1]);
    return app ? detail(app) : undefined;
  }
  if (path === "/api/v1/apps") return withMockInstalls(overview());
  if (/^\/api\/v1\/apps\/[^/]+\/stats$/.test(path)) return usage();
  if (/^\/api\/v1\/apps\/[^/]+\/logs$/.test(path)) return logs();
  if (method === "POST" && /^\/api\/v1\/apps\/[^/]+\/(start|stop|restart)$/.test(path)) return null;
  return undefined;
}
