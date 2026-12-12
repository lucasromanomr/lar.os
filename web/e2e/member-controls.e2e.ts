import { test, expect } from "@playwright/test";
import { mockAppLayoutApi } from "./appLayoutApi";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };

for (const width of [390, 820, 1440]) {
  test.describe(`Member controls at ${width}px`, () => {
    test.use({ viewport: { width, height: 900 }, locale: "pt-BR", hasTouch: width < 1000, reducedMotion: "reduce" });
    test("shows group membership and edits a storage reminder", async ({ page }, info) => {
      test.setTimeout(90000);
      await mockAppLayoutApi(page);
      const person = { username: "ana", id: 2, role: "member", displayName: "Ana", avatarUpdatedAt: null, createdAt: "2026-01-01T00:00:00Z" };
      await page.route("**/api/v1/users", (route) => route.fulfill({ json: [person] }));
      await page.route("**/api/v1/app-access/groups", (route) => route.fulfill({ json: [] }));
      await page.route("**/api/v1/app-access/usage", (route) => route.fulfill({ json: [
        { user: 2, username: "ana", bytes: 5_000_000_000, limitMib: 4096, partial: false, sampledAt: 1796853340 },
      ] }));
      await page.goto("/?open=settings");
      const search = page.getByRole("searchbox", { name: pt["settings.search.placeholder"] });
      await search.fill(pt["groups.title"]);
      await search.press("Enter");
      const add = page.getByText(pt["groups.new"], { exact: true });
      await expect(add).toBeVisible({ timeout: 15000 });
      await page.screenshot({ path: info.outputPath("users.png") });
      await add.click();
      const group = page.getByRole("dialog", { name: pt["groups.new"] });
      await group.getByLabel(pt["groups.name"]).fill("Casa");
      await group.getByRole("switch", { name: "ana" }).click();
      await expect(group.getByRole("switch", { name: "ana" })).toBeChecked();
      await page.screenshot({ path: info.outputPath("group.png") });
      await group.getByRole("button", { name: pt["common.cancel"] }).click();
      await page.locator('[data-anchor="homeUsage.title"]').getByText("ana", { exact: true }).click();
      await expect(page.getByLabel(pt["homeUsage.mib"])).toHaveValue("4096");
      await page.screenshot({ path: info.outputPath("usage.png") });
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width + 1);
    });
  });
}
