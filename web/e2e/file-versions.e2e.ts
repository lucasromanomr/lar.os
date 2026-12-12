import { expect as playwrightExpect, test } from "@playwright/test";
import ptBR from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const expect = playwrightExpect.configure({ timeout: 15_000 });
const viewports = [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }];
const name = "tax + fee.txt";
const folder = "Restored 12345678 vWxb7u";
const snapshot = "12345678".repeat(8);
const previous = { snapshot, time: "2026-12-01T12:00:00Z", sizeBytes: 8192 };

for (const viewport of viewports) {
  test.describe(`Previous versions at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: viewport.width < 1000, isMobile: viewport.width === 390, locale: "pt-BR", reducedMotion: "reduce" });

    test("restores one version into a separate folder and selects the copy", async ({ page }, testInfo) => {
      test.setTimeout(75_000);
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/files/list**", (route) => {
        const path = new URL(route.request().url()).searchParams.get("path") ?? "";
        const entry = { name, path: path ? `${path}/${name}` : name, kind: "file", sizeBytes: path ? previous.sizeBytes : 43, modified: previous.time };
        return route.fulfill({ json: { path, entries: [entry] } });
      });
      await page.route("**/api/v1/backups/plans/1/versions**", (route) => {
        const path = new URL(route.request().url()).searchParams.get("path");
        return route.fulfill({ json: path === name ? [previous] : [] });
      });
      await page.route(`**/api/v1/backups/plans/1/snapshots/${snapshot}/file`, (route) => {
        expect(route.request().method()).toBe("POST");
        expect(route.request().postDataJSON()).toEqual({ path: name });
        return route.fulfill({ json: `${folder}/${name}` });
      });
      await page.goto("/?open=files");
      await page.locator(`[data-path="${name}"]`).click({ button: "right" });
      await page.getByRole("menuitem", { name: ptBR["files.versions.menu"] }).click();
      const sheet = page.getByRole("dialog", { name: ptBR["files.versions.title"] });
      const restore = sheet.getByRole("button", { name: new RegExp(ptBR["files.versions.restore"]) });
      await expect(restore).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: testInfo.outputPath("versions.png") });
      await restore.click();
      await sheet.getByRole("button", { name: ptBR["files.versions.show"] }).click();
      await expect(page.locator(`[data-path="${folder}/${name}"]`)).toHaveAttribute("aria-pressed", "true");
    });
  });
}
