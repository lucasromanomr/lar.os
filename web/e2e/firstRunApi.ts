import type { Page } from "@playwright/test";
import type { AuthUserDto } from "../src/api/generated/AuthUserDto";
import type { SettingsDto } from "../src/api/generated/SettingsDto";
import type { SystemSummaryDto } from "../src/api/generated/SystemSummaryDto";

const summary: SystemSummaryDto = {
  hostname: "laros",
  uptimeSeconds: 1,
  load: [0, 0, 0],
  memoryTotalBytes: 1073741824,
  memoryUsedBytes: 536870912,
  trial: false,
};

export async function mockFirstRunApi(page: Page) {
  let owner: AuthUserDto | null = null;
  const settings: SettingsDto = {
    name: "LarOS",
    language: "en",
    theme: "auto",
    accent: "blue",
    wallpaper: { kind: "builtin", id: "default" },
    timezone: "Etc/UTC",
    updateChannel: "stable",
    autoInstallUpdates: false,
    reduceTransparency: false,
    dockMagnification: true,
  };
  const requests = { authChecks: 0, credentials: [] as unknown[], settingsChanges: [] as unknown[] };

  await page.route("**/api/**", async (route) => {
    const request = route.request();
    const endpoint = `${request.method()} ${new URL(request.url()).pathname}`;
    switch (endpoint) {
      case "GET /api/v1/auth/status":
        requests.authChecks += 1;
        return route.fulfill({ json: { setupRequired: owner === null, user: owner } });
      case "POST /api/v1/auth/setup": {
        const credentials = request.postDataJSON() as { username: string };
        requests.credentials.push(credentials);
        owner = { username: credentials.username, role: "admin" };
        return route.fulfill({ status: 201, json: owner });
      }
      case "PATCH /api/v1/settings": {
        const change: unknown = request.postDataJSON();
        requests.settingsChanges.push(change);
        Object.assign(settings, change);
        return route.fulfill({ json: settings });
      }
      case "GET /api/v1/settings":
        return route.fulfill({ json: settings });
      case "GET /api/v1/system/summary":
        return route.fulfill({ json: summary });
      default:
        return route.fulfill({ status: 404, json: { error: "Unknown test endpoint", code: "not_found" } });
    }
  });

  return requests;
}
