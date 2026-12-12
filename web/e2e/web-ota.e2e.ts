import { expect, test } from "@playwright/test";
import { mockAppLayoutApi } from "./appLayoutApi";

for (const viewport of [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }]) {
  test.describe(`interface update at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: viewport.width < 1000, isMobile: viewport.width === 390, reducedMotion: "reduce" });

    test("switches only the interface and waits for an explicit reload", async ({ page }, testInfo) => {
      await mockAppLayoutApi(page);
      const posts: string[] = [];
      await page.route("**/api/v1/updates", (route) => route.fulfill({ json: {
        currentVersion: "1.0.0", enabled: true, latest: null, updateAvailable: false,
        state: "idle", web: { current: 1, available: 2 },
      } }));
      await page.route("**/api/v1/updates/web/*", (route) => {
        posts.push(route.request().method() + " " + new URL(route.request().url()).pathname);
        return route.fulfill({ json: 2 });
      });
      await page.goto("/?open=settings");
      if (viewport.width === 390) await page.getByRole("button", { name: "General", exact: true }).press("Enter");
      const apply = page.getByRole("button", { name: "Update to r2" });
      await expect(apply).toBeVisible({ timeout: 15_000 });
      await apply.scrollIntoViewIfNeeded();
      const hint = page.getByText("No server restart needed.");
      expect(await hint.evaluate((el) => el.parentElement && el.parentElement.scrollWidth <= el.parentElement.clientWidth)).toBe(true);
      const row = page.getByRole("listitem").filter({ has: apply });
      expect(await row.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
      await expect(row.getByRole("button", { name: "Restore original" })).toBeVisible();
      await page.screenshot({ path: testInfo.outputPath("web-update.png") });
      await apply.click();
      await expect(page.getByRole("button", { name: "Reload page" })).toBeVisible();
      expect(posts).toEqual(["POST /api/v1/updates/web/2"]);
    });
  });
}
