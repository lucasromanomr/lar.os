import { expect, test, type Page } from "@playwright/test";
import type { AppDto } from "../src/api/generated/AppDto";
import type { JobDto } from "../src/api/generated/JobDto";
import { mockAppLayoutApi } from "./appLayoutApi";

const app: AppDto = {
  id: "photo-vault", name: "Photo Vault", icon: null, customName: false, customIcon: false, openInWindow: false,
  webPort: 8080, publicHost: null, webPath: "/", webScheme: "http", source: { kind: "store", storeId: "photo-vault" }, version: "1.0.0",
  installedAt: "2026-12-01T03:00:00Z", status: "running", presence: "running", progress: null, containers: [],
};
const download: JobDto = {
  id: 1, appId: app.id, appName: app.name, appIcon: null, kind: "install", phase: "pulling",
  progress: 0.42, bytesDone: 42, bytesTotal: 100, message: "", error: null, errorCode: null, errorParams: {},
};

/** Deliver one event on each connection. The UI must also catch up on reconnect. */
async function appFeed(page: Page) {
  let apps: AppDto[] = [];
  let jobs: JobDto[] = [];
  let send: ((body: string) => void) | undefined;
  await mockAppLayoutApi(page);
  await page.route("**/api/v1/apps", (route) => route.fulfill({ json: { dockerAvailable: true, apps, otherContainers: [] } }));
  await page.route("**/api/v1/apps/jobs", (route) => route.fulfill({ json: jobs }));
  await page.route("**/api/v1/apps/presence", (route) => route.fulfill({ json: { dockerAvailable: true, apps: [] } }));
  await page.route("**/api/v1/apps/events", async (route) => {
    const body = await new Promise<string>((resolve) => { send = resolve; });
    await route.fulfill({ contentType: "text/event-stream", body });
  });
  await page.addInitScript((id) => {
    localStorage.setItem("lar.desktop.dock", JSON.stringify(["store", "installed", "installed:" + id]));
  }, app.id);
  return async (job: JobDto, installed: AppDto[]) => {
    await expect.poll(() => Boolean(send), { timeout: 15_000 }).toBe(true);
    apps = installed;
    jobs = [job];
    send?.(`event: job\ndata: ${JSON.stringify(job)}\n\n`);
    send = undefined;
  };
}

test.use({ viewport: { width: 1440, height: 900 }, reducedMotion: "reduce" });

test("Store, Apps and a pinned icon follow the same job without a page reload", async ({ page }, info) => {
  test.setTimeout(60_000);
  const publish = await appFeed(page);
  await page.goto("/?open=store");
  const dock = page.getByRole("navigation", { name: "Dock", exact: true });
  const store = page.getByRole("dialog", { name: "Store", exact: true });
  const apps = page.getByRole("dialog", { name: "Apps", exact: true });
  const install = store.getByRole("button", { name: "Install", exact: true });
  await expect(install).toBeEnabled();
  await dock.getByRole("button", { name: "Apps", exact: true }).click();
  await expect(apps).toBeVisible();

  await publish(download, []);
  for (const surface of [store, apps, dock]) {
    await expect(surface.getByRole("progressbar", { name: "Installing" }).first()).toHaveAttribute("aria-valuenow", "42");
  }
  await expect(install).toHaveCount(0);
  await page.screenshot({ path: info.outputPath("downloading.png") });

  const done: JobDto = { ...download, phase: "done", progress: 1, bytesDone: 100 };
  await publish(done, [app]);
  await expect(store.getByRole("button", { name: "Open", exact: true })).toBeEnabled();
  await expect(apps.getByRole("button", { name: "Stop", exact: true })).toBeEnabled();
  await expect(page.getByRole("progressbar", { name: "Installing" })).toHaveCount(0);

  await publish({ ...done, id: 2, kind: "remove" }, []);
  await expect(install).toBeEnabled();
  await expect(apps.getByText(app.name, { exact: true })).toHaveCount(0);
  await expect(dock.getByRole("button", { name: app.name })).toHaveCount(0);
});
