import { expect as playwrightExpect, test } from "@playwright/test";
import ptBR from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const expect = playwrightExpect.configure({ timeout: 15_000 });

for (const width of [390, 820, 1440]) {
  test.describe(`Tutorials at ${width}px`, () => {
    test.use({ viewport: { width, height: width === 390 ? 844 : 900 }, hasTouch: width < 1000, locale: "pt-BR", reducedMotion: "reduce" });

    test("finds a guide, opens it by keyboard and reaches its destination", async ({ page }, testInfo) => {
      test.setTimeout(90_000);
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      await page.route("**/api/v1/account/profile", (route) => route.fulfill({ json: { username: "ana", displayName: "Ana", avatarUpdatedAt: null, createdAt: "2026-01-01T00:00:00Z" } }));
      await page.goto("/?open=settings");
      const settings = page.getByRole("dialog", { name: ptBR["apps.settings"] });
      const search = settings.getByRole("searchbox", { name: ptBR["settings.search.placeholder"] });
      await search.fill("tutoriais criar backup");
      await search.press("Enter");
      const lesson = settings.locator('[data-anchor="tutorials.backup.title"]');
      await expect(lesson).toBeFocused();
      await expect(lesson.locator("details")).toHaveAttribute("open", "");
      await expect(lesson).toBeInViewport();
      const summary = lesson.locator("summary");
      await summary.press("Space");
      await expect(lesson.locator("details")).not.toHaveAttribute("open", "");
      await summary.press("Enter");
      const open = lesson.getByRole("button");
      await expect(open).toBeVisible();
      for (const density of ["smallest", "large", "default"]) {
        await page.evaluate((value) => { document.documentElement.dataset.density = value; }, density);
        if (width < 1000) expect(await open.evaluate((node) => node.getBoundingClientRect().height)).toBeGreaterThanOrEqual(44);
        expect(await lesson.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBe(true);
      }
      await lesson.scrollIntoViewIfNeeded();
      await expect(open).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: testInfo.outputPath("tutorials.png") });
      await open.click();
      await expect(settings.getByText("Household", { exact: true })).toBeVisible();
    });
  });
}

test("members can reopen help from global search and see only their own destinations", async ({ page }) => {
  test.setTimeout(90_000);
  await mockAppLayoutApi(page);
  await page.route("**/api/v1/auth/status", (route) => route.fulfill({
    json: { setupRequired: false, user: { username: "ana", role: "member" } },
  }));
  await page.goto("/?open=settings");
  const settings = page.getByRole("dialog", { name: "Settings" });
  await settings.getByRole("button", { name: "Help and tutorials" }).click();
  await expect(settings.locator("[data-anchor]")).toHaveCount(4);
  await expect(settings.locator('[data-anchor="tutorials.backup.title"]')).toHaveCount(0);
  const guide = settings.locator('[data-anchor="tutorials.search.title"]');
  await guide.locator("summary").click();
  await guide.getByRole("button").click();
  const global = page.getByRole("combobox", { name: "Search" });
  await global.fill("tutorials");
  await global.press("Enter");
  await expect(global).toHaveCount(0);
  await expect(guide).toBeVisible();
  const files = settings.locator('[data-anchor="tutorials.files.title"]');
  await files.locator("summary").click();
  await files.getByRole("button").click();
  await expect(page.getByRole("dialog", { name: "Files" })).toBeVisible();
});
