import { expect as playwrightExpect, test } from "@playwright/test";
import ptBR from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const expect = playwrightExpect.configure({ timeout: 15_000 });
const viewports = [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }];

for (const viewport of viewports) {
  test.describe(`Automatic tags at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: viewport.width < 1000, isMobile: viewport.width === 390, locale: "pt-BR", reducedMotion: "reduce" });

    test("preview never saves a rule and the final save targets the open folder", async ({ page }, testInfo) => {
      test.setTimeout(90_000);
      await mockAppLayoutApi(page);
      const saved: unknown[] = [];
      await page.route("**/api/v1/files/upload-tags**", (route) => {
        const req = route.request();
        const url = new URL(req.url());
        if (req.method() === "POST") {
          expect(url.searchParams.get("name")).toBe(ptBR["files.autoTags.example"]);
          return route.fulfill({ json: "green" });
        }
        expect(url.searchParams.get("path")).toBe("");
        if (req.method() === "GET") return route.fulfill({ json: [] });
        saved.push(req.postDataJSON());
        return route.fulfill({ status: 204 });
      });
      await page.goto("/?open=files");
      const files = page.getByRole("dialog", { name: ptBR["apps.files"] });
      await expect(files.locator('[data-path="Documents"]')).toBeVisible();
      const more = files.getByRole("button", { name: ptBR["files.more"], exact: true });
      if (await more.isVisible()) {
        await more.click();
        await page.getByRole("menuitem", { name: ptBR["files.autoTags.menu"] }).click();
      } else {
        await files.getByRole("button", { name: ptBR["files.autoTags.menu"] }).click();
      }
      const sheet = page.getByRole("dialog", { name: ptBR["files.autoTags.title"] });
      const button = (name: string) => sheet.getByRole("button", { name, exact: true });
      await button(ptBR["files.autoTags.add"]).click();
      await sheet.getByRole("combobox").selectOption("green");
      await button(ptBR["files.autoTags.preview"]).click();
      await expect(sheet.getByRole("status")).toHaveText(ptBR["files.autoTags.match"].replace("{tag}", ptBR["files.tags.green"]));
      expect(saved).toEqual([]);
      const save = button(ptBR["common.save"]);
      await expect(save).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: testInfo.outputPath("upload-tags.png") });
      await save.click();
      await expect(sheet).toBeHidden();
      expect(saved).toEqual([[{ extension: "pdf", color: "green" }]]);
    });
  });
}
