import { expect, test } from "@playwright/test";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const plan = {
  appId: "photo-vault", name: "Photo Vault", libraryService: "photos", supported: true, installed: false,
  ports: [], webPort: null, env: [], notes: null,
  permissions: {
    hostNetwork: false, privileged: false, hostProcesses: false, dockerSocket: false, devices: [],
    capabilities: [], sharedFolders: [], systemPaths: [], securityOptions: [], elevated: false,
  },
};

for (const viewport of [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }]) {
  test.describe(`Store library at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: viewport.width < 1000, isMobile: viewport.width < 640, locale: "pt-BR", reducedMotion: "reduce" });

    test("chooses a folder without granting write access", async ({ page }, info) => {
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/apps/plan?**", (route) => route.fulfill({ json: plan }));
      await page.route("**/api/v1/files/list?**", (route) => {
        const path = new URL(route.request().url()).searchParams.get("path");
        const entries = path ? [] : ["Media", "Documents", "Users", "AppData"].map((name) => ({ kind: "dir", name, path: name }));
        return route.fulfill({ json: { path, entries } });
      });
      await page.route("**/api/v1/apps/install", (route) => route.fulfill({ status: 202, json: { appId: plan.appId, jobId: 14 } }));
      await page.goto("/?open=store");
      await page.getByRole("button", { name: pt["apps.store.get"], exact: true }).first().click();
      await page.getByRole("button", { name: new RegExp(pt["apps.store.library.label"]) }).click();
      const picker = page.getByRole("dialog", { name: pt["apps.store.library.choose"] });
      await expect(picker.getByRole("button", { name: "Media" })).toBeVisible();
      await expect(picker.getByText("Users")).toHaveCount(0);
      await expect(picker.getByText("AppData")).toHaveCount(0);
      await page.screenshot({ path: info.outputPath("library-picker.png") });
      await picker.getByRole("button", { name: "Media" }).click();
      await picker.getByRole("button", { name: pt["apps.store.library.use"] }).click();
      await expect(page.getByRole("switch", { name: pt["apps.store.library.write"] })).not.toBeChecked();
      await expect(page.getByText(/\/laros-library/)).toBeVisible();
      await page.screenshot({ path: info.outputPath("library-review.png") });
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(viewport.width + 1);
      const request = page.waitForRequest("**/api/v1/apps/install");
      await page.getByRole("button", { name: pt["apps.store.install.background"] }).click();
      expect((await request).postDataJSON()).toMatchObject({ library: { service: "photos", folder: "Media", writable: false } });
    });
  });
}
