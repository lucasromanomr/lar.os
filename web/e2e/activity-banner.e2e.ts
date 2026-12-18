import { expect, type Page, test } from "@playwright/test";
import type { JobDto } from "../src/api/generated/JobDto";
import type { NotificationDto } from "../src/api/generated/NotificationDto";
import { mockAppLayoutApi } from "./appLayoutApi";

const job: JobDto = {
  id: 14, appId: "vault", appName: "Photo Vault", appIcon: null, kind: "install", phase: "pulling",
  progress: 0.42, bytesDone: 42, bytesTotal: 100, message: "", error: null, errorCode: null, errorParams: {},
};

async function mockActivity(page: Page) {
  await mockAppLayoutApi(page);
  let latest = job;
  const items: NotificationDto[] = [];
  let connected = false;
  let finish = () => {};
  const result = new Promise<void>((resolve) => { finish = resolve; });
  await page.route("**/api/v1/notifications?*", (route) => route.fulfill({ json: { items, unread: items.length } }));
  await page.route("**/api/v1/apps/jobs", (route) => route.fulfill({ json: [latest] }));
  await page.route("**/api/v1/apps/jobs/14/log", (route) => route.fulfill({ json: { job: latest, lines: [] } }));
  await page.route("**/api/v1/apps/events", async (route) => {
    if (connected) await result;
    connected = true;
    return route.fulfill({ contentType: "text/event-stream", body: `event: job\ndata: ${JSON.stringify(latest)}\n\n` });
  });
  return (failed = false) => {
    latest = { ...latest, phase: failed ? "failed" : "done", progress: 1, error: "private diagnostic" };
    items.push({
      id: 9, category: "apps", code: failed ? "app_job_failed" : "app_job_installed", params: { app: job.appName },
      message: "Photo Vault", level: "info", createdAt: new Date().toISOString(), read: false,
    });
    finish();
  };
}

for (const viewport of [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }]) {
  const phone = viewport.width === 390;
  test.describe(`Activity at ${viewport.width}px`, () => {
    test.use({ viewport, isMobile: phone, hasTouch: viewport.width < 1000, reducedMotion: phone ? "reduce" : "no-preference" });

    test("leaves shell controls reachable and follows a dismissed install", async ({ page }, testInfo) => {
      const finish = await mockActivity(page);
      await page.goto("/");
      const region = page.getByRole("region", { name: "System activity" });
      const banner = region.getByRole("listitem");
      const bell = page.getByRole("button", { name: "Notifications", exact: true });
      await expect(banner).toContainText("Photo Vault");
      await expect(banner.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "42");
      await expect(bell).toBeVisible();
      await bell.click({ trial: true });
      const bounds = await banner.boundingBox();
      if (!bounds) throw new Error("Activity banner was not rendered");
      expect(bounds.x).toBeGreaterThan(0);
      expect(bounds.x + bounds.width).toBeLessThan(viewport.width);
      await page.screenshot({ path: testInfo.outputPath("banner.png"), animations: "disabled" });
      await banner.getByRole("button", { name: "Hide banner" }).click();
      await expect(banner).toHaveCount(0);
      await bell.click();
      const center = page.getByRole("region", { name: "Notifications", exact: true });
      await expect(center).toContainText("In progress");
      await expect(center).not.toContainText("No notifications");
      await center.getByRole("button", { name: /Photo Vault/ }).click();
      const log = page.getByRole("dialog", { name: "Install log: Photo Vault" });
      await expect(log).toBeVisible();
      await log.getByRole("button", { name: "Close", exact: true }).last().click();
      await expect(log).toHaveCount(0);
      finish(phone);
      await expect(banner).toContainText(phone ? "Install failed" : "App installed");
      await expect(banner).not.toContainText("private diagnostic");
      await page.screenshot({ path: testInfo.outputPath("result.png"), animations: "disabled" });
      await expect(page.getByRole("button", { name: "Notifications, 1 unread" })).toBeVisible();
      await banner.getByRole("button", { name: /Photo Vault/ }).click();
      await expect(log).toBeVisible();
    });
  });
}


test.describe("Compact activity", () => {
  test.use({ viewport: { width: 320, height: 640 }, isMobile: true, hasTouch: true, locale: "pt-BR" });

  test("keeps Portuguese activity and the first widgets inside their slots", async ({ page }, testInfo) => {
    const finish = await mockActivity(page);
    await page.goto("/");
    const banner = page.getByRole("region", { name: "Atividade do sistema" }).getByRole("listitem");
    await expect(banner).toContainText("Photo Vault");
    await expect(banner.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "42");
    await page.getByRole("button", { name: "Notificações", exact: true }).click({ trial: true });
    const storage = page.getByRole("heading", { name: "Armazenamento", exact: true });
    await expect(storage).toBeVisible();
    expect(await storage.evaluate((el) => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight)).toBe(true);
    const system = page.getByRole("region", { name: "Sistema", exact: true });
    await expect(system.getByRole("progressbar")).toHaveCount(3);
    expect(await system.evaluate((card) => {
      const bounds = card.getBoundingClientRect();
      return [...card.querySelectorAll('[role="progressbar"]')].every((ring) => {
        const rect = ring.getBoundingClientRect();
        return rect.left >= bounds.left && rect.right <= bounds.right && rect.bottom <= bounds.bottom;
      });
    })).toBe(true);
    const server = page.getByText("LarOS", { exact: true }).first();
    await expect(server).toBeVisible();
    const serverBounds = await server.boundingBox();
    const bannerBounds = await banner.boundingBox();
    if (!serverBounds || !bannerBounds) throw new Error("Missing server name or activity");
    expect(bannerBounds.y + bannerBounds.height).toBeLessThanOrEqual(serverBounds.y);
    await page.screenshot({ path: testInfo.outputPath("phone-pt.png"), animations: "disabled" });
    finish(true);
    await expect(banner).toContainText("Falha ao instalar");
  });
});
