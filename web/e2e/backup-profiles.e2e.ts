import { expect, test } from "@playwright/test";
import { mockAppLayoutApi } from "./appLayoutApi";

for (const width of [390, 820, 1440]) {
  test.describe(`backup plans at ${width}px`, () => {
    test.use({ viewport: { width, height: 844 }, hasTouch: width < 1000, reducedMotion: "reduce" });

    test("fits all schedule choices and changes the backup contents", async ({ page }, testInfo) => {
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      await page.goto("/?open=settings");
      await page.getByRole("button", { name: "Backups", exact: true }).press("Enter");
      await page.getByRole("button", { name: "New backup", exact: true }).click();
      const dialog = page.getByRole("dialog", { name: "New backup" });
      const profile = dialog.getByLabel("Backup contents");
      await expect(profile).toHaveValue("system");
      await profile.selectOption("appSettings");
      await profile.selectOption("full");
      await profile.selectOption("custom");
      await expect(dialog.getByLabel("Other files and folders")).toBeVisible();
      const modes = dialog.getByRole("radiogroup", { name: "Back up by itself" });
      await expect(modes.getByRole("radio")).toHaveCount(4);
      await modes.getByRole("radio", { name: "Monthly" }).click();
      await dialog.getByLabel("Day of month").fill("31");
      for (const element of [dialog, modes]) {
        expect(await element.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
      }
      const save = dialog.getByRole("button", { name: "Save", exact: true });
      await expect(save).toBeInViewport({ ratio: 1 });
      const positions = await modes.getByRole("radio").evaluateAll((buttons) => buttons.map((el) => el.getBoundingClientRect().top));
      expect(new Set(positions).size).toBe(width === 390 ? 2 : 1);
      await page.screenshot({ path: testInfo.outputPath("schedule.png") });
      await modes.getByRole("radio", { name: "Manual" }).click();
      await expect(dialog.getByLabel("Day of month")).toHaveCount(0);
      await expect(dialog.getByLabel("Time", { exact: true })).toHaveCount(0);
    });
  });
}
