import { expect, type Page, test } from "@playwright/test";
import type { AppDto } from "../src/api/generated/AppDto";
import { mockAppLayoutApi } from "./appLayoutApi";

const original: AppDto = {
  id: "notes", name: "Lab Notes", icon: null, customName: false, customIcon: false, openInWindow: false,
  webPort: null, publicHost: null, webPath: "/", webScheme: "http", source: { kind: "custom" }, version: null,
  installedAt: "2026-01-01T00:00:00Z", status: "running", presence: "running", progress: null, containers: [],
};
const renamed = "Lab Notes updated";

async function mockShellApps(page: Page) {
  await mockAppLayoutApi(page);
  let app = original;
  let reads = 0;
  let connected = false;
  let send: () => void = () => {};
  const event = new Promise<void>((resolve) => { send = resolve; });
  await page.route("**/api/v1/apps", (route) => {
    reads += 1;
    return route.fulfill({ json: { dockerAvailable: true, apps: [app], otherContainers: [] } });
  });
  await page.route("**/api/v1/desktop/layout", (route) => route.fulfill({ json: { items: [] } }));
  await page.route("**/api/v1/apps/jobs", (route) => route.fulfill({ json: [] }));
  await page.route("**/api/v1/apps/presence", (route) => route.fulfill({ json: { dockerAvailable: true, apps: [] } }));
  await page.route("**/api/v1/apps/events", async (route) => {
    // Deliver the initial SSE response only after the UI has opened its consumers.
    if (connected) return route.fulfill({ status: 503 });
    connected = true;
    await event;
    return route.fulfill({ contentType: "text/event-stream", body: `event: app\ndata: ${JSON.stringify({ appId: app.id, action: "rename" })}\n\n` });
  });
  await page.addInitScript(() => {
    localStorage.setItem("lar.desktop.dock", JSON.stringify(["installed:notes"]));
    localStorage.setItem("lar.home", JSON.stringify({ widgets: [], apps: [], dock: ["store", "files", "terminal", "installed"] }));
  });
  return {
    count: () => reads,
    rename: () => { app = { ...app, name: renamed }; send(); },
  };
}

for (const viewport of [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }]) {
  const phone = viewport.width === 390;
  test.describe(`shell app requests at ${viewport.width}px`, () => {
    test.use({ viewport, isMobile: phone, hasTouch: viewport.width < 1000, reducedMotion: "reduce" });

    test("shares installed apps and refreshes once on an app event", async ({ page }) => {
      const apps = await mockShellApps(page);
      await page.goto("/");
      const dock = page.getByRole("navigation", { name: "Dock", exact: true });
      if (phone) {
        await expect(page.getByRole("button", { name: original.name, exact: true })).toBeVisible();
      } else {
        await expect(dock.getByRole("button", { name: original.name, exact: true })).toBeVisible();
        await dock.getByRole("button", { name: "All apps", exact: true }).click();
        const launcher = page.getByRole("dialog", { name: "All apps", exact: true });
        await expect(launcher.getByRole("button", { name: original.name, exact: true })).toBeVisible();
      }
      expect(apps.count()).toBe(1);

      apps.rename();
      await expect(page.getByRole("button", { name: renamed, exact: true })).toBeVisible();
      if (phone) {
        // A tablet entering or leaving Split View can switch layouts without signing in again.
        await page.setViewportSize({ width: 820, height: 1180 });
      } else {
        await page.keyboard.press("Escape");
      }
      await expect(dock.getByRole("button", { name: renamed, exact: true })).toBeVisible();
      expect(apps.count()).toBe(2);
    });
  });
}
