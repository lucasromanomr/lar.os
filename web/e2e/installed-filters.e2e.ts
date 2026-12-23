import { expect, test } from "@playwright/test";
import type { AppDto } from "../src/api/generated/AppDto";
import type { AppsOverviewDto } from "../src/api/generated/AppsOverviewDto";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const photos: AppDto = {
  id: "photos", name: "Fotos", icon: null, customName: false, customIcon: false, openInWindow: false,
  webPort: null, publicHost: null, webPath: "/", webScheme: "http", source: { kind: "custom" }, version: null,
  installedAt: "2026-12-01T00:00:00Z", status: "running", presence: "running", progress: null, containers: [],
};
const overview: AppsOverviewDto = {
  dockerAvailable: true,
  apps: [photos, { ...photos, id: "music", name: "Música", status: "partial", presence: "partial" }],
  otherContainers: [{ id: "db", name: "Database", image: "db", state: "running", status: "", ports: [], project: null, service: null }],
};

for (const width of [390, 820, 1440]) {
  test.describe(`Installed filters at ${width}px`, () => {
    test.use({ viewport: { width, height: 860 }, hasTouch: width < 1000, isMobile: width === 390, locale: "pt-BR", reducedMotion: "reduce" });

    test("narrows the list without changing the active page and restores all apps", async ({ page }, info) => {
      test.setTimeout(60_000);
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/apps", (route) => route.fulfill({ json: overview }));
      await page.goto("/?open=installed");
      const list = width === 390
        ? page.getByRole("dialog", { name: pt["apps.installed"] })
        : page.getByRole("navigation", { name: pt["apps.installed"] });
      const input = list.getByRole("searchbox", { name: pt["installed.filter.search"] });
      const state = list.getByRole("combobox", { name: pt["installed.filter.state"] });
      await expect(input).toBeInViewport({ ratio: 1, timeout: 15_000 });
      await input.fill("musica");
      await state.selectOption("attention");
      await expect(list.getByRole("button", { name: /Fotos/ })).toHaveCount(0);
      await expect(list.getByRole("button", { name: /Música/ })).toBeVisible();
      if (width !== 390) await expect(page.getByRole("heading", { name: "Fotos", exact: true })).toBeVisible();
      await page.screenshot({ path: info.outputPath("filtered.png") });
      await list.getByRole("button", { name: /Música/ }).click();
      await expect(page.getByRole("heading", { name: "Música", exact: true })).toBeVisible();
      if (width === 390) await list.getByRole("button", { name: pt["common.back"], exact: true }).click();
      await expect(input).toHaveValue("musica");
      await expect(state).toHaveValue("attention");
      await state.selectOption("stopped");
      await expect(list.getByText(pt["installed.filter.empty"])).toBeVisible();
      await expect(list.getByRole("button", { name: pt["installed.other"] })).toBeVisible();
      await list.getByRole("button", { name: pt["installed.filter.reset"] }).click();
      await expect(state).toHaveValue("all");
      await expect(input).toHaveValue("");
      await expect(list.getByRole("button", { name: /Fotos/ })).toBeVisible();
    });
  });
}
