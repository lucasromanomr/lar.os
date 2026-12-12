import { expect as playwrightExpect, test } from "@playwright/test";
import ptBR from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const expect = playwrightExpect.configure({ timeout: 15_000 });
for (const width of [390, 820, 1440]) {
  test.describe(`Settings search at ${width}px`, () => {
    test.use({ viewport: { width, height: 900 }, hasTouch: width < 1000, locale: "pt-BR", reducedMotion: "reduce" });
    test("opens an internal appearance group, returns to results and clears a query", async ({ page }, testInfo) => {
      test.setTimeout(90_000);
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      await page.goto("/?open=settings");
      const settings = page.getByRole("dialog", { name: ptBR["apps.settings"] });
      const search = settings.getByRole("searchbox", { name: ptBR["settings.search.placeholder"] });
      await search.fill("aparencia tamanho dos icones");
      const result = settings.getByRole("button", { name: /Tamanho dos ícones Aparência/ });
      await expect(result).toBeVisible();
      await page.screenshot({ path: testInfo.outputPath("search.png") });
      await search.press("Enter");
      const group = settings.locator('[data-anchor="settings.appearance.iconSize"]');
      await expect(group).toBeFocused();
      await expect(group).toBeInViewport();
      await expect(settings.locator('[data-anchor="settings.appearance.theme"]')).toHaveCount(0);
      await page.screenshot({ path: testInfo.outputPath("icons.png") });
      if (width === 390) {
        await settings.getByRole("button", { name: ptBR["common.back"], exact: true }).click();
        await expect(result).toBeVisible();
      }
      await search.fill("xyzxyz");
      await expect(settings.getByText(ptBR["settings.search.empty"])).toBeVisible();
      await search.press("Escape");
      await expect(search).toHaveValue("");
      await search.fill("aparencia");
      await search.press("Enter");
      await expect(settings.locator('[data-anchor="settings.appearance.theme"]')).toBeVisible();
      const themeChoices = settings.locator('[data-anchor="settings.appearance.theme"] [role=radio]');
      const tops = await themeChoices.evaluateAll((items) => items.map((item) => item.getBoundingClientRect().top));
      expect(new Set(tops).size).toBe(1);
      const firstColor = settings.locator('[data-anchor="settings.appearance.accent"] [role=radio]').first();
      await expect(firstColor).toBeInViewport({ ratio: 1 });
      if (width < 1000) await expect(firstColor).toHaveCSS("height", "44px");
      await page.screenshot({ path: testInfo.outputPath("style.png") });
    });
  });
}
