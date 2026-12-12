import { expect, test } from "@playwright/test";
import { mockAppLayoutApi } from "./appLayoutApi";

for (const viewport of [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }]) {
  const touch = viewport.width < 1000;
  test.describe(`window controls at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: touch, isMobile: viewport.width === 390, reducedMotion: "reduce" });

    test("keeps full hit targets and a compact Dock margin above the safe area", async ({ page }, testInfo) => {
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      await page.goto("/?open=settings");
      const settings = page.getByRole("dialog", { name: "Settings", exact: true });
      const header = settings.locator("header").first();
      const close = header.getByRole("button", { name: "Close", exact: true });
      await expect(close).toBeVisible({ timeout: 15_000 });
      if (viewport.width !== 390) {
        await expect(header.locator("[data-tone]").first()).toHaveCSS("width", "22px");
        await expect(header.getByRole("button")).toHaveCount(5);
      }
      for (const button of await header.getByRole("button").all()) {
        await expect(button.locator("svg")).toHaveCSS("width", "14px");
        const target = touch ? "44px" : "32px";
        await expect(button).toHaveCSS("width", target);
        await expect(button).toHaveCSS("height", target);
      }
      await page.screenshot({ path: testInfo.outputPath("window.png") });
      await close.click();
      await expect(settings).not.toBeVisible();
      const dock = page.getByRole("navigation", { name: "Dock", exact: true });
      await expect(dock).toBeVisible();
      const gap = () => dock.evaluate((nav) => innerHeight - nav.getBoundingClientRect().bottom);
      await expect.poll(gap).toBeCloseTo(4, 0);
      await page.addStyleTag({ content: ":root { --safe-bottom: 21px !important; }" });
      await expect.poll(gap).toBeCloseTo(25, 0);
      await page.screenshot({ path: testInfo.outputPath("safe-dock.png") });
    });
  });
}
