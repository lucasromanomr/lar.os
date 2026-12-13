import { expect, test } from "@playwright/test";
import ptBR from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const offer = (version: string) => ptBR["settings.version"].replace("{version}", version);

for (const width of [390, 820, 1440]) {
  test.describe(`software update at ${width}px`, () => {
    test.use({ viewport: { width, height: 900 }, hasTouch: width < 1000, locale: "pt-BR", reducedMotion: "reduce" });
    test("detects a new offer in the shell and opens the update page", async ({ page }, testInfo) => {
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      await page.route("**/api/v1/updates/progress", (route) => route.fulfill({ json: null }));
      let version: string | null = null;
      let reads = 0;
      await page.route("**/api/v1/updates", (route) => {
        expect(route.request().method()).toBe("GET");
        reads += 1;
        return route.fulfill({ json: {
          currentVersion: "0.4.0", enabled: true, channel: "stable", autoInstall: false,
          latest: version ? { version, publishedAt: null, notes: "", notesUrl: "" } : null,
          updateAvailable: Boolean(version), lastCheckedAt: null, state: "idle", progress: null, errorCode: null,
        } });
      });
      await page.goto("/");
      await expect.poll(() => reads).toBeGreaterThan(0);
      await expect(page.getByRole("button", { name: new RegExp(offer("0.5.0")) })).toHaveCount(0);

      version = "0.5.0";
      await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
      const first = page.getByRole("button", { name: new RegExp(offer("0.5.0")) });
      await expect(first).toBeVisible();
      await expect(first).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: testInfo.outputPath("banner.png") });
      await page.getByRole("button", { name: ptBR["activity.hide"], exact: true }).click();
      const before = reads;
      await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
      await expect.poll(() => reads).toBeGreaterThan(before);
      await expect(first).toHaveCount(0);

      version = "0.6.0";
      await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
      const next = page.getByRole("button", { name: new RegExp(offer("0.6.0")) });
      await next.focus();
      await next.press("Enter");
      const settings = page.getByRole("dialog", { name: ptBR["apps.settings"] });
      await expect(settings.getByRole("heading", { name: ptBR["settings.general.update"], exact: true })).toBeVisible();
      await expect(settings.getByRole("button", { name: ptBR["settings.update.checkNow"], exact: true })).toBeVisible();
      if (width === 390) await settings.getByRole("button", { name: ptBR["common.back"], exact: true }).click();
      const general = settings.getByRole("button", { name: ptBR["settings.general"], exact: true });
      const updates = settings.getByRole("button", { name: ptBR["settings.general.update"], exact: true });
      await expect(general).toBeVisible();
      await expect(updates).toBeVisible();
      const generalTop = await general.evaluate((element) => element.getBoundingClientRect().top);
      const updateTop = await updates.evaluate((element) => element.getBoundingClientRect().top);
      expect(generalTop).toBeLessThan(updateTop);
      await page.screenshot({ path: testInfo.outputPath("settings.png") });
    });
  });
}
