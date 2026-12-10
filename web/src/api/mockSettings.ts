// Fake app settings for `VITE_MOCK=1`: kept in memory, with a fake `reconfigure` job when
// a change would restart the app.
import type { AppSettingsDto } from "./generated/AppSettingsDto";
import type { AppSettingsPatch } from "./generated/AppSettingsPatch";
import type { AppSettingsSaved } from "./generated/AppSettingsSaved";
import type { GpuDto } from "./generated/GpuDto";
import { mockUpdated, startMockJob } from "./mockJobs";
import { mockUpdates, mockVersions } from "./mockVersions";

const saved = new Map<string, AppSettingsDto>();

/** A Raspberry Pi 5: its render node and hardware codec nodes. */
const GPU: GpuDto = {
  renderNodes: ["/dev/dri/renderD128"],
  videoDevices: ["/dev/video19", "/dev/media0"],
  groups: [44, 993],
  nvidia: false,
  available: true,
};

const initial = (id: string): AppSettingsDto => ({
  autoUpdate: false,
  restart: "file",
  memoryMib: null,
  readOnly: [],
  network: "default",
  gpu: "none",
  imagePolicy: "follow",
  binds: id === "movie-night" ? ["/DATA/Media/Movies", "/DATA/AppData/movie-night/config"] : [`/DATA/AppData/${id}`],
});

function patch(id: string, body: AppSettingsPatch): AppSettingsSaved {
  const old = saved.get(id) ?? initial(id);
  const next: AppSettingsDto = {
    ...old,
    ...body,
    memoryMib: body.memoryMib === undefined ? old.memoryMib : body.memoryMib === 0 ? null : body.memoryMib,
    binds: old.binds,
  };
  saved.set(id, next);
  const restarts = Object.keys(body).some((key) => key !== "autoUpdate");
  return { settings: next, job: restarts ? startMockJob(id, "reconfigure") : null };
}

/** Answers `/api/v1/apps/{id}/settings`, `/versions` and `/updates`, or `undefined` for anything else. */
export function settingsMockRoute(method: string, url: URL, body: unknown): unknown {
  if (url.pathname === "/api/v1/apps/gpu") return GPU;
  const pinned = (app: string) => saved.get(app)?.imagePolicy === "pinned";
  if (url.pathname === "/api/v1/apps/updates") return mockUpdates((app) => mockUpdated.has(app), pinned);
  const versions = url.pathname.match(/^\/api\/v1\/apps\/([^/]+)\/versions$/)?.[1];
  if (versions !== undefined) return mockVersions(versions, mockUpdated.has(versions), pinned(versions));
  const id = url.pathname.match(/^\/api\/v1\/apps\/([^/]+)\/settings$/)?.[1];
  if (id === undefined) return undefined;
  if (method === "PATCH") return patch(id, body as AppSettingsPatch);
  return saved.get(id) ?? initial(id);
}
