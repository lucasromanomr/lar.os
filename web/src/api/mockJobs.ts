// Fake job backend for `VITE_MOCK=1`: installs and updates advance with the clock, so the
// progress UI can be seen without a server.
import type { ConvertRequest } from "./generated/ConvertRequest";
import type { ConvertedAppDto } from "./generated/ConvertedAppDto";
import type { InstallPreviewDto } from "./generated/InstallPreviewDto";
import type { JobDto } from "./generated/JobDto";
import type { JobKindDto } from "./generated/JobKindDto";
import type { JobLogDto } from "./generated/JobLogDto";
import { mockRemoveAddress } from "./mocks/appAddressRows";
import { recordMockAppAddress } from "./mocks/appAddresses";
import { addressScenario } from "./mocks/appAddressScenario";
import { mockJobLog } from "./mocks/jobLog";
import { seedName } from "./mocks/storeSeeds";

const MiB = 1024 ** 2;
/** How long a fake job runs: long enough to watch its log fill in. */
const RUN_MS = 15_000;

type Started = { job: Omit<JobDto, "phase" | "progress" | "bytesDone" | "message" | "error" | "errorCode" | "errorParams">; at: number; applied?: boolean };
const started: Started[] = [];
let nextId = 1;

/** Ids of apps the mock "installed" during this page's life. */
export const mockInstalled = new Set<string>();
/** Ids of apps the mock removed or updated, so lists and update badges follow. */
export const mockRemoved = new Set<string>();
export const mockUpdated = new Set<string>();

/** Starts a fake job that runs with the clock. */
export function startMockJob(appId: string, kind: JobKindDto, pullImages = kind !== "remove" && kind !== "reconfigure"): { jobId: number; appId: string } {
  const id = nextId++;
  const bytesTotal = pullImages ? 180 * MiB : 0;
  started.push({ job: { id, appId, appName: seedName(appId), appIcon: null, kind, bytesTotal }, at: Date.now() });
  return { jobId: id, appId };
}

if (addressScenario === "addresses-install") {
  startMockJob("notes-hub", "install");
  const install = started[0];
  if (install) install.at -= RUN_MS - 5_000;
}

/** Where a fake job is now: pulling for 70% of its time, then starting, then done. */
export function snapshot(run: Started, now = Date.now()): JobDto {
  const { job, at } = run;
  const progress = Math.min(1, (now - at) / RUN_MS);
  const phase = progress >= 1 ? "done" : job.kind === "remove" ? "removing" : job.bytesTotal > 0 && progress < 0.7 ? "pulling" : "starting";
  if (phase === "done" && !run.applied) {
    run.applied = true;
    if (job.kind === "install") {
      mockInstalled.add(job.appId);
      recordMockAppAddress(job.appId);
    }
    if (job.kind === "remove") {
      mockInstalled.delete(job.appId);
      mockRemoved.add(job.appId);
      mockRemoveAddress(job.appId);
    }
    if (job.kind === "update") mockUpdated.add(job.appId);
  }
  const bytesDone = Math.round(job.bytesTotal * Math.min(1, progress / 0.7));
  return { ...job, phase, progress, bytesDone, message: phase === "pulling" ? "example/app:1.4.2" : "", error: null, errorCode: null, errorParams: {} };
}

function plan(storeId: string): InstallPreviewDto {
  const hostNetwork = ["home-brain", "dns-shield", "tunnel"].includes(storeId);
  const devices = storeId === "tunnel" ? ["/dev/net/tun"] : storeId === "movie-night" ? ["/dev/dri"] : [];
  const capabilities = storeId === "dns-shield" || storeId === "tunnel" ? ["NET_ADMIN"] : [];
  // Same rule as the server: host access of any kind, devices or capabilities.
  const elevated = hostNetwork || devices.length > 0 || capabilities.length > 0;
  return {
    appId: storeId,
    name: storeId,
    supported: storeId !== "pennies",
    installed: mockInstalled.has(storeId),
    webPort: 8096,
    permissions: {
      hostNetwork,
      privileged: storeId === "home-brain",
      hostProcesses: false,
      dockerSocket: false,
      devices,
      capabilities,
      sharedFolders: ["/DATA/Media"],
      systemPaths: storeId === "home-brain" ? ["/run/dbus"] : [],
      securityOptions: [],
      elevated,
    },
    ports: [
      { service: "web", port: 8096, target: 8096, protocol: "tcp", hostPort: 8096, inUse: true, suggestion: 8097 },
      { service: "web", port: 1900, target: 1900, protocol: "udp", hostPort: 1900, inUse: false, suggestion: null },
    ],
    notes: { en: "Default username: `admin`\nDefault password: `changeme`", ptBr: "Usuário padrão: `admin`\nSenha padrão: `changeme`" },
    env: [
      { services: ["web"], name: "TZ", value: "America/Sao_Paulo", need: "set", description: null },
      { services: ["web"], name: "ACCESS_TOKEN", value: "", need: "missing", description: { en: "Token from your account page", ptBr: "Token da página da sua conta" } },
      { services: ["web"], name: "JWT_SECRET", value: "", need: "generated", description: null },
    ],
  };
}

const CONVERTED =
  "services:\n  web:\n    image: nginx:alpine\n    restart: unless-stopped\n    ports:\n      - 8080:80\n    volumes:\n      - /DATA/web:/usr/share/nginx/html:ro\n";

/** A fixed conversion: enough to see the review step. */
function convert(body: ConvertRequest): ConvertedAppDto {
  const base = plan("web");
  const ports = [{ service: "web", port: 8080, target: 80, protocol: "tcp", hostPort: 8080, inUse: false, suggestion: null }];
  return {
    compose: body.kind === "compose" ? body.compose : CONVERTED,
    warnings: body.kind === "dockerRun" ? ["--rm is ignored: apps are kept until removed"] : [],
    preview: { ...base, name: "Web", webPort: 8080, ports, notes: null, env: [], permissions: { ...base.permissions, sharedFolders: ["/DATA/web"] } },
  };
}

/** Every fake job as it is now, oldest first. */
export function mockJobsNow(): JobDto[] {
  return started.map((s) => snapshot(s));
}

/** The log of fake job `id`, or `undefined` for one that never ran. */
function jobLog(id: number): JobLogDto | undefined {
  const run = started.find((s) => s.job.id === id);
  if (!run) return undefined;
  const job = snapshot(run);
  return { job, lines: mockJobLog(job, run.at, job.progress) };
}

/** Answers job paths, or `undefined` for anything else. */
export function jobsMockRoute(method: string, url: URL, body: unknown): unknown {
  const path = url.pathname;
  if (/^\/api\/v1\/apps\/[^/]+\/install-cost$/.test(path)) {
    return { arch: "amd64", freeBytes: null, downloadBytes: null, cachedBytes: null };
  }
  if (path === "/api/v1/apps/plan") return plan(url.searchParams.get("storeId") ?? "");
  if (path === "/api/v1/apps/jobs") return started.map((s) => snapshot(s));
  const log = path.match(/^\/api\/v1\/apps\/jobs\/(\d+)\/log$/);
  if (log) return jobLog(Number(log[1]));
  if (method === "POST" && path === "/api/v1/apps/install") return startMockJob((body as { storeId: string }).storeId, "install");
  if (method === "POST" && path === "/api/v1/apps/custom/convert") return convert(body as ConvertRequest);
  if (method === "POST" && path === "/api/v1/apps/custom") return startMockJob((body as { id: string }).id, "install");
  const action = path.match(/^\/api\/v1\/apps\/([^/]+)\/(update|rollback)$/);
  // Imported apps have no earlier version to go back to: fall through to a 404.
  if (action?.[1] === "home-brain" && action[2] === "rollback") return undefined;
  if (method === "POST" && action) return startMockJob(action[1] ?? "", action[2] === "update" ? "update" : "rollback");
  if (method === "POST" && /^\/api\/v1\/apps\/[^/]+\/repair-permissions$/.test(path)) return { created: 0, fixed: 3 };
  const removed = path.match(/^\/api\/v1\/apps\/([^/]+)$/);
  if (method === "DELETE" && removed) return startMockJob(removed[1] ?? "", "remove");
  return undefined;
}
