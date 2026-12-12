import { expect as playwrightExpect, test, type Page } from "@playwright/test";
import ptBR from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const expect = playwrightExpect.configure({ timeout: 15_000 });
const viewports = [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }];

/** Both toolbars expose the same sort choices. */
async function openSort(page: Page) {
  const files = page.getByRole("dialog", { name: ptBR["apps.files"] });
  const action = (name: string) => files.getByRole("button", { name, exact: true });
  await action(ptBR["files.more"]).or(action(ptBR["files.sort.label"])).press("Enter");
  await expect(page.getByRole("menu")).toBeVisible();
}

for (const viewport of viewports) {
  const phone = viewport.width === 390;
  const touch = viewport.width < 1000;
  test.describe(`Files preferences at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: touch, isMobile: phone, locale: "pt-BR", reducedMotion: "reduce" });

    test("restores the folder order after reload and hides Recents across tabs", async ({ page, context }, testInfo) => {
      test.setTimeout(90_000);
      await mockAppLayoutApi(page);
      await page.goto("/?open=files");
      const files = page.getByRole("dialog", { name: ptBR["apps.files"] });
      const menuOption = (name: string) => page.getByRole("menuitemcheckbox", { name, exact: true });
      await expect(files.locator('[data-path="Documents"]')).toBeVisible();
      await openSort(page);
      await menuOption(ptBR["files.sort.size"]).click();
      await openSort(page);
      await menuOption(ptBR["files.sort.descending"]).click();
      await page.goto("/?open=files");
      await expect(files.locator('[data-path="Documents"]')).toBeVisible();
      await openSort(page);
      await expect(menuOption(ptBR["files.sort.size"])).toBeChecked();
      await expect(menuOption(ptBR["files.sort.descending"])).toBeChecked();
      const reset = menuOption(ptBR["files.sort.default"]);
      await reset.scrollIntoViewIfNeeded();
      await expect(reset).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: testInfo.outputPath("sort.png") });
      await reset.click();
      const sidebar = files.getByRole("button", { name: ptBR["common.showSidebar"], exact: true });
      if (phone) await sidebar.click();
      const recents = files.getByRole("button", { name: ptBR["files.recents.title"], exact: true });
      await recents.click();
      await expect(files.getByText(ptBR["files.recents.empty"])).toBeVisible();

      const settings = await context.newPage();
      await mockAppLayoutApi(settings);
      await settings.goto("/?open=settings");
      const panel = settings.getByRole("dialog", { name: ptBR["apps.settings"] });
      await panel.getByRole("button", { name: ptBR["settings.files"], exact: true }).click();
      const direction = panel.getByRole("combobox", { name: ptBR["files.prefs.direction"] });
      await direction.selectOption("descending");
      const toggle = panel.getByRole("switch", { name: ptBR["files.prefs.showRecents"] });
      await panel.getByText(ptBR["files.prefs.showRecents.hint"]).scrollIntoViewIfNeeded();
      await toggle.click();
      await expect(toggle).not.toBeChecked();
      await expect(toggle).toBeInViewport({ ratio: 1 });
      await settings.screenshot({ path: testInfo.outputPath("settings.png") });
      await page.bringToFront();
      await expect(files.locator('[data-path="Documents"]')).toBeVisible();
      if (phone) await sidebar.click();
      await expect(files.getByRole("button", { name: ptBR["files.home"], exact: true })).toBeVisible();
      await expect(recents).toHaveCount(0);
    });
  });
}
