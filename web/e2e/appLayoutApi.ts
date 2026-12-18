import type { Page } from "@playwright/test";
import type { AppsOverviewDto } from "../src/api/generated/AppsOverviewDto";
import type { BackupsDto } from "../src/api/generated/BackupsDto";
import type { StoreAppSummaryDto } from "../src/api/generated/StoreAppSummaryDto";
import type { StoreHomeDto } from "../src/api/generated/StoreHomeDto";
import type { SystemMetricsDto } from "../src/api/generated/SystemMetricsDto";

export const backupFolder = "Volumes/Backup Disk/LarOS/scheduled-copies-for-the-whole-household";

export const metrics: SystemMetricsDto = {
  cpu: { totalPercent: 1, perCorePercent: [1] },
  memory: { totalBytes: 8_000_000, usedBytes: 1_000_000, swapUsedBytes: 0, swapTotalBytes: 0 },
  disks: [{ device: "/dev/sda1", mountPoint: "/mnt/archive", fsType: "ext4", totalBytes: 8_000_000, usedBytes: 6_720_000 }],
  network: [],
  temperatureCelsius: 40,
};

const app: StoreAppSummaryDto = {
  id: "photo-vault", storeId: "casaos", name: "Photo Vault", tagline: "Back up photos from your phone", category: "Media",
  developer: "Photo Vault", icon: "", thumbnail: null, architectures: ["arm64"], version: "1.0.0", webPort: null,
  runsHere: true, systemAccess: false, updatedAt: null,
};

const store: StoreHomeDto = {
  featured: [app], recommended: [], recentlyUpdated: [], categories: [], appCount: 1, fetchedAt: "2026-12-01T03:00:00Z",
};

const backups: BackupsDto = {
  available: true, busy: false, restore: null, testingPlanId: null,
  plans: [{
    id: 1, folder: backupFolder, createdAt: "2026-12-01T03:00:00Z", nextRun: null, lastRun: null, lastTest: null,
    settings: {
      name: "Household", system: true, allApps: true, apps: [], folders: [], stopApps: true, restoreTest: false,
      retention: { last: 3, daily: 7, weekly: 4, monthly: 6 }, schedule: { enabled: false, repeat: "daily", time: "03:00" },
    },
  }],
};

const responses: Record<string, unknown> = {
  "/api/v1/auth/status": { setupRequired: false, user: { username: "owner", role: "admin" } },
  "/api/v1/account/approvals": [],
  "/api/v1/system/metrics": metrics,
  "/api/v1/files/list": { path: "", entries: [{ path: "Documents", name: "Documents", kind: "dir", sizeBytes: 0, modified: "2026-12-01T03:00:00Z" }] },
  "/api/v1/files/sidebar": { places: null },
  "/api/v1/store": store,
  "/api/v1/store/sources": [],
  "/api/v1/apps": { dockerAvailable: true, apps: [], otherContainers: [] } satisfies AppsOverviewDto,
  "/api/v1/apps/updates": [],
  "/api/v1/backups": backups,
};

/** Serves a signed-in owner and stable data for the app layout checks. */
export async function mockAppLayoutApi(page: Page) {
  await page.route("**/api/**", async (route) => {
    const path = new URL(route.request().url()).pathname;
    // A disconnected event stream makes Monitor use its regular HTTP polling fallback.
    const payload = responses[path];
    if (route.request().method() === "GET" && payload !== undefined) return route.fulfill({ json: payload });
    return route.fulfill({ status: 404, json: { code: "not_found", error: "Unknown test endpoint" } });
  });
}
