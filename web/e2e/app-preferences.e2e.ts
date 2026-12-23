import { expect, test } from "@playwright/test";
import type { AppProtectionDto } from "../src/api/generated/AppProtectionDto";
import type { AppSettingsDto } from "../src/api/generated/AppSettingsDto";
import type { AppSettingsPatch } from "../src/api/generated/AppSettingsPatch";
import type { AppsOverviewDto } from "../src/api/generated/AppsOverviewDto";
import ptBR from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const overview: AppsOverviewDto = {
  dockerAvailable: true, otherContainers: [],
  apps: [{
    id: "photos", name: "Photos", icon: null, customName: false, customIcon: false, openInWindow: false,
    webPort: 8080, publicHost: null, webPath: "/photos", webScheme: "https", source: { kind: "custom" }, version: "1.2",
    installedAt: "2026-12-01T00:00:00Z", status: "running", presence: "running", progress: null, containers: [],
  }],
};

const settings: AppSettingsDto = {
  displayName: null, iconUrl: null, autoUpdate: false, openInWindow: false, restart: "file", memoryMib: 512,
  readOnly: [], network: "default", gpu: "none", imagePolicy: "follow", imageTags: [], binds: ["/files/photos"],
  ports: [], env: [], volumes: [], labels: [], services: ["web", "database"], notes: { en: "private-notes", ptBr: null },
  filePorts: [{ service: "web", hostPort: 8080, containerPort: 80, protocol: "tcp" }],
  fileServices: [
    { service: "web", imageTag: "latest", restart: "unless-stopped", memory: "256m", network: "default", env: ["TZ"], labels: [], binds: [{ index: 0, readOnly: true }] },
    { service: "database", imageTag: "16-alpine", restart: "always", memory: "1g", network: "custom", env: ["DATABASE_PASSWORD"], labels: [], binds: [] },
  ],
};

const protection: AppProtectionDto = {
  required: true, planId: 3, plans: [{ id: 3, name: "Diário" }],
  included: ["/apps/photos", "/files/AppData/photos"], skipped: [], canRestoreLatest: true,
  points: [{
    planId: 3, createdAt: "2026-12-01T12:00:00Z", version: "1.1", snapshot: "a".repeat(64),
    images: ["photos@sha256:" + "a".repeat(64)], configuration: "b".repeat(64), skipped: [],
  }],
};

for (const viewport of [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }]) {
  test.describe(`Installed app preferences at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: viewport.width < 1000, isMobile: viewport.width === 390, locale: "pt-BR", reducedMotion: "reduce" });

    test("keeps service settings readable and only sends changed fields", async ({ page }, info) => {
      test.setTimeout(90_000);
      await mockAppLayoutApi(page);
      const patches: AppSettingsPatch[] = [];
      let saved = settings;
      let editorRequests = 0;
      await page.route("**/api/v1/apps", (route) => route.fulfill({ json: overview }));
      await page.route("**/api/v1/apps/photos/compose", (route) => {
        editorRequests++;
        return route.fulfill({ json: { yaml: "", edited: false } });
      });
      await page.route("**/api/v1/apps/photos/settings", (route) => {
        if (route.request().method() === "GET") return route.fulfill({ json: saved });
        const patch = route.request().postDataJSON() as AppSettingsPatch;
        patches.push(patch);
        saved = { ...saved, ...patch, memoryMib: null };
        return route.fulfill({ json: { settings: saved, job: null } });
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
      await expect(sheet.getByRole("status").filter({ hasText: ptBR["installed.settings.saved"] })).toBeVisible();
      const tagsPage = nav.getByRole("button", { name: ptBR["installed.advanced.imageTags"] });
      await tagsPage.press("Enter");
      if (viewport.width === 390) {
        await expect.poll(() => tagsPage.evaluate((button) => {
          const bounds = button.getBoundingClientRect();
          return Math.min(bounds.left, innerWidth - bounds.right);
        })).toBeGreaterThanOrEqual(8);
      }
      const tag = sheet.getByRole("textbox", { name: ptBR["installed.tags.label"].replace("{service}", "web") });
      await expect(tag).toHaveAttribute("placeholder", "latest");
      await tag.fill("nginx:1.5");
      await expect(save).toBeDisabled();
      await tag.fill("1.5");
      await expect(save).toBeInViewport({ ratio: 1 });
      await sheet.screenshot({ path: info.outputPath("image-tags.png") });
      await save.click();
      await expect(sheet.getByRole("status").filter({ hasText: ptBR["installed.settings.saved"] })).toBeVisible();
      expect(patches[1]).toEqual({ imageTags: [{ service: "web", tag: "1.5" }] });
      await sheet.getByRole("button", { name: ptBR["installed.tags.restore"].replace("{service}", "web") }).click();
      await expect(tag).toHaveValue("");
      await save.click();
      await expect(sheet.getByRole("status").filter({ hasText: ptBR["installed.settings.saved"] })).toBeVisible();
      expect(patches[2]).toEqual({ imageTags: [] });
      await page.route("**/api/v1/apps/photos/protection", (route) => route.fulfill({ json: protection }));
      await nav.getByRole("button", { name: ptBR["installed.protection.title"] }).press("Enter");
      await expect(sheet.getByText("/files/AppData/photos")).toBeVisible();
      const restore = sheet.getByRole("button", { name: ptBR["installed.protection.restore"] });
      // Center the last action so fractional scroll offsets cannot clip it against the footer.
      await restore.evaluate((node) => node.scrollIntoView({ block: "center", behavior: "instant" }));
      await expect(restore).toBeInViewport({ ratio: 1 });
      expect(await sheet.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBe(true);
      await sheet.screenshot({ path: info.outputPath("protection.png") });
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
