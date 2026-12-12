// Fake app settings for `VITE_MOCK=1`: kept in memory, with a fake `reconfigure` job when
// a change would restart the app.
import type { AppDependencyDto } from "./generated/AppDependencyDto";
import type { AppSettingsDto } from "./generated/AppSettingsDto";
import type { AppSettingsPatch } from "./generated/AppSettingsPatch";
import type { AppSettingsSaved } from "./generated/AppSettingsSaved";
import type { GpuDto } from "./generated/GpuDto";
import { mockUpdated, startMockJob } from "./mockJobs";
import { mockUpdates, mockVersions } from "./mockVersions";

const dependencies = new Map<string, AppDependencyDto[]>();
const saved = new Map<string, AppSettingsDto>();

/** A Raspberry Pi 5: its render node and hardware codec nodes. */
const GPU: GpuDto = {
  renderNodes: ["/dev/dri/renderD128"],
  videoDevices: ["/dev/video19", "/dev/media0"],
  groups: [44, 993],
  nvidia: false,
  available: true,
};

/** Variables of the demo media server, enough to fill the editor. */
const MOVIE_ENV: readonly [string, string][] = [
  ["TZ", "America/Sao_Paulo"],
  ["PUID", "1000"],
  ["PGID", "1000"],
  ["PUBLISHED_SERVER_URL", "https://movies.home.lan"],
];

const initial = (id: string): AppSettingsDto => ({
  autoUpdate: false,
  openInWindow: false,
  restart: "file",
  memoryMib: null,
  readOnly: [],
  network: "default",
  gpu: "none",
  imagePolicy: "follow",
  imageTags: [],
  binds: id === "movie-night" ? ["/DATA/Media/Movies", "/DATA/AppData/movie-night/config"] : [`/DATA/AppData/${id}`],
  displayName: null,
  iconUrl: null,
  ports: id === "movie-night" ? [{ service: id, containerPort: 8920, protocol: "tcp", hostPort: 18920 }, { service: id, containerPort: 1900, protocol: "udp", hostPort: 11900 }] : [],
  env: id === "movie-night" ? MOVIE_ENV.map(([name, value]) => ({ service: id, name, value })) : [],
  volumes: id === "movie-night" ? [{ service: id, hostPath: "/DATA/Media/Shows", containerPath: "/media/shows", readOnly: true }] : [],
  labels: id === "movie-night" ? [{ service: id, key: "traefik.http.routers.movies.rule", value: "Host(`movies.home.lan`)" }] : [],
  services: id === "home-brain" ? [id, `${id}-db`] : [id],
  fileServices: [
    { service: id, imageTag: id === "movie-night" ? "1.4.2" : id === "home-brain" ? "latest" : "stable", restart: "unless-stopped", memory: "512m", network: "default", env: ["TZ", "PUID", "PGID"], labels: ["app.title"], binds: [{ index: 0, readOnly: false }] },
    ...(id === "home-brain" ? [{ service: `${id}-db`, imageTag: "16", restart: "always" as const, memory: null, network: "default" as const, env: [], labels: [], binds: [] }] : []),
  ],
  filePorts: [{ service: id, containerPort: 8096, protocol: "tcp", hostPort: 8096 }],
  notes: id === "movie-night" ? { en: "Default username: `admin`\nDefault password: `changeme`", ptBr: "Usuário padrão: `admin`\nSenha padrão: `changeme`" } : null,
});

/** An app of the list with the name and icon the user chose in the mock settings. */
export function mockNamed<T extends { id: string; name: string; icon: string | null }>(app: T): T & { customName: boolean; customIcon: boolean } {
  const s = saved.get(app.id);
  return { ...app, name: s?.displayName ?? app.name, icon: s?.iconUrl ?? app.icon, customName: Boolean(s?.displayName), customIcon: Boolean(s?.iconUrl) };
}

function patch(id: string, body: AppSettingsPatch): AppSettingsSaved {
  const old = saved.get(id) ?? initial(id);
  const next: AppSettingsDto = {
    ...old,
    ...body,
    memoryMib: body.memoryMib === undefined ? old.memoryMib : body.memoryMib === 0 ? null : body.memoryMib,
    binds: old.binds,
  };
  saved.set(id, next);
  const restarts = Object.keys(body).some((key) => !["autoUpdate", "displayName", "iconUrl", "openInWindow"].includes(key));
  return { settings: next, job: restarts ? startMockJob(id, "reconfigure", body.imageTags !== undefined) : null };
}

/** Answers `/api/v1/apps/{id}/settings`, `/versions` and `/updates`, or `undefined` for anything else. */
export function settingsMockRoute(method: string, url: URL, body: unknown): unknown {
  const owner = url.pathname.match(/^\/api\/v1\/apps\/([^/]+)\/dependencies$/)?.[1];
  if (owner) {
    if (method === "PUT") dependencies.set(owner, body as AppDependencyDto[]);
    return { links: dependencies.get(owner) ?? [], waitingFor: null };
  }
  if (url.pathname === "/api/v1/apps/gpu") return GPU;
  const tags = (app: string) => saved.get(app)?.imageTags ?? [];
  const pinned = (app: string) => saved.get(app)?.imagePolicy === "pinned";
  if (url.pathname === "/api/v1/apps/updates") return mockUpdates((app) => mockUpdated.has(app), pinned, tags);
  const versions = url.pathname.match(/^\/api\/v1\/apps\/([^/]+)\/versions$/)?.[1];
  if (versions !== undefined) return mockVersions(versions, mockUpdated.has(versions), pinned(versions), tags(versions));
  const id = url.pathname.match(/^\/api\/v1\/apps\/([^/]+)\/settings$/)?.[1];
  if (id === undefined) return undefined;
  if (method === "PATCH") return patch(id, body as AppSettingsPatch);
  return saved.get(id) ?? initial(id);
}
