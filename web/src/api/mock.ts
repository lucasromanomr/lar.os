// Fake backend for `VITE_MOCK=1`: development without the server, and screenshots.
// Sign-in accepts any password except "wrong" (401) and "toomany" (429).
// Open the app with `?setup` to see the first-access form, and add `trial` (`?setup&trial`)
// to act like `LAR_TRIAL=1`: the summary says so and time zone changes answer 403 trial_mode.

import { desktopMock } from "./mocks/desktop";
import type { ServerAddressesDto } from "./generated/ServerAddressesDto";
import type { SystemSummaryDto } from "./generated/SystemSummaryDto";
import type { AuthStatus, Credentials, ProcessInfo, SystemMetrics } from "./contracts";
import { mockLinks } from "./mockLinks";
import { appComposeMock } from "./mocks/appCompose";
import { disksMock } from "./mocks/disks";
import { ddnsMock } from "./mocks/ddns";
import { dnsMock } from "./mocks/dns";
import { dockerSpaceMock } from "./mocks/dockerSpace";
import { sshMock } from "./mocks/ssh";
import { vmsMock } from "./mocks/vms";
import { wireguardMock } from "./mocks/wireguard";
import { accountMock } from "./mocks/account";
import { appAccessMock } from "./mocks/appAccess";
import { sharedFoldersMock } from "./mocks/sharedFolders";
import { passkeysMock } from "./mocks/passkeys";
import { secondFactorMock, twoFactorMock } from "./mocks/twoFactor";
import { apiTokensMock } from "./mocks/apiTokens";
import { approvalsMock } from "./mocks/approvals";
import { usersMock } from "./mocks/users";
import { filesMock } from "./mocks/files";
import { factoryResetMock } from "./mocks/factoryReset";
import { powerMock } from "./mocks/power";
import { weatherMock } from "./mocks/weather";
import { journalMock } from "./mocks/journal";
import { remoteAccessMock } from "./mocks/remoteAccess";
import { remoteMountsMock } from "./mocks/remoteMounts";
import type { MockRoute } from "./mocks/respond";
import { settingsMock } from "./mocks/settings";
import { updatesMock } from "./mocks/updates";
import { storeSourcesMock } from "./mocks/storeSources";
import { notificationsMock } from "./mocks/notifications";
import { activityMock } from "./mocks/activity";
import { automationsMock } from "./mocks/automations";
import { backupsMock } from "./mocks/backups";
import { historyMock } from "./mocks/history";
import { upsMock } from "./mocks/ups";
import { settingsTransferMock } from "./mocks/settingsTransfer";

/** Per-feature mocks, asked in order once the request is signed in. */
const FEATURE_MOCKS: readonly MockRoute[] = [appAccessMock, sharedFoldersMock, twoFactorMock, passkeysMock, apiTokensMock, approvalsMock, accountMock, usersMock, desktopMock, settingsMock, appComposeMock, disksMock, filesMock, remoteMountsMock, powerMock, remoteAccessMock, dockerSpaceMock, updatesMock, storeSourcesMock, factoryResetMock, journalMock, sshMock, dnsMock, weatherMock, vmsMock, notificationsMock, backupsMock, wireguardMock, historyMock, automationsMock, activityMock, ddnsMock, upsMock, settingsTransferMock];
import { networkMock } from "./mockNetwork";
import { sharesMock } from "./mockShares";
import { appsMockRoute } from "./mockApps";
import { settingsMockRoute } from "./mockSettings";
import { jobsMockRoute } from "./mockJobs";

const GiB = 1024 ** 3;
const USER_KEY = "lar.mock.user";
const startedAt = Date.now();
let demoUsername: string | null = null;

function storedUser(): string | null {
  return globalThis.sessionStorage?.getItem(USER_KEY) ? demoUsername ?? "lucas" : null;
}

/** `sessionStorage["lar.mock.role"] = "member"` shows what a member sees. */
function mockRole(): "admin" | "member" {
  return globalThis.sessionStorage?.getItem("lar.mock.role") === "member" ? "member" : "admin";
}

function setUser(username: string | null): void {
  demoUsername = username;
  if (username === null) globalThis.sessionStorage?.removeItem(USER_KEY);
  // Retain only the demo session flag across reloads. The entered name stays in memory.
  else globalThis.sessionStorage?.setItem(USER_KEY, "signed-in");
}

function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

/** Smooth pseudo-random wave in 0..1, so numbers move like a real machine. */
function wave(seed: number, seconds: number): number {
  return 0.5 + 0.35 * Math.sin(seconds / 7 + seed) + 0.15 * Math.sin(seconds / 2.3 + seed * 3);
}

function metrics(): SystemMetrics {
  const s = (Date.now() - startedAt) / 1000;
  const cores = [0, 1, 2, 3].map((i) => Math.round(wave(i, s) * 700) / 10);
  return {
    cpu: { totalPercent: cores.reduce((a, b) => a + b, 0) / cores.length, perCorePercent: cores },
    memory: {
      totalBytes: 8 * GiB,
      usedBytes: Math.round((2.6 + wave(9, s) * 0.8) * GiB),
      swapTotalBytes: 2 * GiB,
      swapUsedBytes: Math.round(0.18 * GiB),
    },
    disks: [
      { mountPoint: "/", device: "/dev/nvme0n1p2", fsType: "ext4", totalBytes: 476 * GiB, usedBytes: 131 * GiB },
      { mountPoint: "/boot/firmware", device: "/dev/nvme0n1p1", fsType: "vfat", totalBytes: 0.5 * GiB, usedBytes: 0.07 * GiB },
      { mountPoint: "/mnt/storage", device: "/dev/sda1", fsType: "ext4", totalBytes: 3726 * GiB, usedBytes: 3130 * GiB },
    ],
    network: [
      { interface: "eth0", rxBytesPerSec: Math.round(wave(4, s) * 2_400_000), txBytesPerSec: Math.round(wave(5, s) * 380_000) },
      { interface: "wlan0", rxBytesPerSec: Math.round(wave(6, s) * 9_000), txBytesPerSec: Math.round(wave(7, s) * 3_000) },
    ],
    temperatureCelsius: 48 + wave(8, s) * 9,
  };
}

const NAMES = ["lar-server", "dockerd", "containerd", "jellyfin", "immich-server", "postgres", "redis-server", "smbd", "nmbd", "sshd", "systemd", "systemd-journald", "NetworkManager", "cloudflared", "tailscaled", "node", "python3", "nginx", "cron", "bash"];

function processes(sort: string, limit: number): ProcessInfo[] {
  const s = (Date.now() - startedAt) / 1000;
  const list = Array.from({ length: 64 }, (_, i): ProcessInfo => {
    const name = NAMES[i % NAMES.length] ?? "worker";
    return {
      pid: 100 + i * 37,
      name,
      user: i % 3 === 0 ? "root" : i % 3 === 1 ? "lar" : "999",
      cpuPercent: Math.round(wave(i, s) * (i < 6 ? 40 : 4) * 10) / 10,
      memoryBytes: Math.round((i < 6 ? 400 : 40) * wave(i + 20, 0) * 1024 ** 2),
      command: `/usr/bin/${name} --config /etc/${name}/config.toml`,
    };
  });
  const key = sort === "memory" ? "memoryBytes" : "cpuPercent";
  return list.sort((a, b) => b[key] - a[key]).slice(0, limit);
}

function route(method: string, url: URL, body: unknown): Response {
  const user = storedUser();
  const path = url.pathname;
  const signedIn = user !== null;

  if (path === "/api/v1/auth/status") {
    const status: AuthStatus = {
      setupRequired: !signedIn && globalThis.location?.search.includes("setup") === true,
      user: user ? { username: user, role: mockRole() } : null,
    };
    return json(200, status);
  }
  if (method === "POST" && (path === "/api/v1/auth/login" || path === "/api/v1/auth/setup")) {
    const { username, password } = body as Credentials;
    if (password === "wrong") return json(401, { error: "invalid credentials", code: "unauthorized" });
    if (password === "toomany") return json(429, { error: "too many attempts", code: "rate_limited" });
    if (password === "twofactor") return json(200, { challenge: "mock-challenge" });
    setUser(username);
    return json(path.endsWith("setup") ? 201 : 200, { username, role: mockRole() });
  }
  if (method === "POST" && path === "/api/v1/auth/two-factor") return secondFactorMock(body, () => setUser("lucas"));
  if (method === "POST" && path === "/api/v1/auth/logout") {
    setUser(null);
    return new Response(null, { status: 204 });
  }
  if (!signedIn) return json(401, { error: "sign in required", code: "unauthorized" });

  if (path === "/api/v1/system/summary") {
    const summary: SystemSummaryDto = {
      hostname: "lar",
      uptimeSeconds: 3 * 86_400 + 4 * 3_600 + 720 + Math.floor((Date.now() - startedAt) / 1000),
      load: [0.42, 0.51, 0.47],
      memoryTotalBytes: 8 * GiB,
      memoryUsedBytes: 3 * GiB,
      trial: trialMode(),
    };
    return json(200, summary);
  }
  if (path === "/api/v1/system/addresses") {
    const addresses: ServerAddressesDto = { hostname: "lar", names: ["lar", "lar.local", "laros.tail1234.ts.net"], ips: ["100.101.102.103", "192.168.8.181", "fd7a:115c:a1e0::1"] };
    return json(200, addresses);
  }
  if (path === "/api/v1/system/metrics") return json(200, metrics());
  if (path === "/api/v1/system/processes") {
    const limit = Number(url.searchParams.get("limit") ?? 50);
    return json(200, processes(url.searchParams.get("sort") ?? "cpu", limit));
  }
  if (path.startsWith("/api/v1/links")) return mockLinks(method, path, body);
  if (trialMode() && method === "PATCH" && path === "/api/v1/settings" && typeof body === "object" && body !== null && "timezone" in body) {
    return json(403, { error: "disabled in trial mode to protect the existing installation", code: "trial_mode" });
  }
  for (const mock of FEATURE_MOCKS) {
    const response = mock(method, url, body);
    if (response) return response;
  }
  const feature = networkMock(method, path, body) ?? sharesMock(method, path, body);
  if (feature) return feature;
  const answer = jobsMockRoute(method, url, body) ?? settingsMockRoute(method, url, body) ?? appsMockRoute(method, url);
  if (answer === null) return new Response(null, { status: 204 });
  if (answer !== undefined) return json(200, answer);
  return json(404, { error: "not found", code: "not_found" });
}

function trialMode(): boolean {
  return globalThis.location?.search.includes("trial") === true;
}

export async function mockFetch(input: string, init?: RequestInit): Promise<Response> {
  await new Promise((resolve) => setTimeout(resolve, 120));
  const body = typeof init?.body === "string" ? (JSON.parse(init.body) as unknown) : undefined;
  return route(init?.method ?? "GET", new URL(input, "http://mock.local"), body);
}
