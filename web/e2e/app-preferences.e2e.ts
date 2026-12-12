import { expect, test } from "@playwright/test";
import type { AppSettingsDto } from "../src/api/generated/AppSettingsDto";
import type { AppsOverviewDto } from "../src/api/generated/AppsOverviewDto";
import ptBR from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const overview: AppsOverviewDto = {
  dockerAvailable: true, otherContainers: [],
  apps: [{
    id: "photos", name: "Photos", icon: null, customName: false, customIcon: false, openInWindow: false,
    webPort: 8080, webPath: "/photos", webScheme: "https", source: { kind: "custom" }, version: "1.2",
    installedAt: "2026-12-01T00:00:00Z", status: "running", presence: "running", progress: null, containers: [],
  }],
};

const settings: AppSettingsDto = {
  displayName: null, iconUrl: null, autoUpdate: false, openInWindow: false, restart: "file", memoryMib: 512,
  readOnly: [], network: "default", gpu: "none", imagePolicy: "follow", binds: ["/files/photos"],
  ports: [], env: [], volumes: [], labels: [], services: ["web", "database"], notes: { en: "private-notes", ptBr: null },
  filePorts: [{ service: "web", hostPort: 8080, containerPort: 80, protocol: "tcp" }],
  fileServices: [
    { service: "web", restart: "unless-stopped", memory: "256m", network: "default", env: ["TZ"], labels: [], binds: [{ index: 0, readOnly: true }] },
    { service: "database", restart: "always", memory: "1g", network: "custom", env: ["DATABASE_PASSWORD"], labels: [], binds: [] },
  ],
};

for (const viewport of [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }]) {
  test.describe(`Installed app preferences at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: viewport.width < 1000, isMobile: viewport.width === 390, locale: "pt-BR", reducedMotion: "reduce" });

    test("keeps service settings readable and only sends changed fields", async ({ page }, info) => {
      test.setTimeout(90_000);
      await mockAppLayoutApi(page);
      const patches: unknown[] = [];
      let editorRequests = 0;
      await page.route("**/api/v1/apps", (route) => route.fulfill({ json: overview }));
      await page.route("**/api/v1/apps/photos/compose", (route) => {
        editorRequests++;
        return route.fulfill({ json: { yaml: "", edited: false } });
      });
      await page.route("**/api/v1/apps/photos/settings", (route) => {
        if (route.request().method() === "GET") return route.fulfill({ json: settings });
        patches.push(route.request().postDataJSON());
        return route.fulfill({ json: { settings: { ...settings, memoryMib: null }, job: null } });
      });
      await page.goto("/?open=installed");
      if (viewport.width === 390) await page.getByRole("dialog", { name: ptBR["apps.installed"] }).getByRole("button", { name: "Photos", exact: true }).click();
      await page.locator("header").filter({ hasText: "Photos" }).getByRole("button", { name: ptBR["installed.menu.settingsShort"], exact: true }).click();
      const sheet = page.getByRole("dialog", { name: ptBR["installed.settings.sheetTitle"].replace("{name}", "Photos") });
      const url = "https://127.0.0.1:8080/photos";
      await expect(sheet.getByRole("link", { name: url })).toHaveAttribute("href", url);
      await expect(sheet.getByRole("button", { name: ptBR["installed.defaults.copy"] })).toBeVisible();
      await expect(sheet.getByText("Compose · 256m")).toBeVisible();
      await expect(sheet.getByText("8080 → 80/TCP")).toBeVisible();
      await expect(sheet.getByText("private-notes")).toHaveCount(0);
      await expect(sheet.getByText("DATABASE_PASSWORD")).toHaveCount(0);
      const nav = sheet.getByRole("navigation");
      await sheet.screenshot({ path: info.outputPath("overview.png") });
      await nav.getByRole("button", { name: ptBR["installed.settings.runtime"] }).press("Enter");
      const save = sheet.getByRole("button", { name: ptBR["installed.settings.save"] });
      await expect(save).toBeDisabled();
      await sheet.getByLabel(ptBR["installed.settings.memory"], { exact: true }).fill("");
      await expect(sheet.getByText(ptBR["installed.settings.restartNote"])).toBeVisible();
      await sheet.screenshot({ path: info.outputPath("runtime.png") });
      await save.click();
      await expect(save).toBeDisabled();
      expect(patches).toEqual([{ memoryMib: 0 }]);
      await nav.getByRole("button", { name: ptBR["installed.advanced.env"] }).click();
      await expect(sheet.getByText("DATABASE_PASSWORD")).toBeVisible();
      await sheet.getByRole("button", { name: /DATABASE_PASSWORD/ }).click();
      await expect(sheet.getByLabel(ptBR["installed.advanced.envValue"], { exact: true })).toHaveAttribute("type", "password");
      await sheet.screenshot({ path: info.outputPath("variables.png") });
      expect(editorRequests).toBe(0);
      expect(await sheet.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBe(true);
    });
  });
}
