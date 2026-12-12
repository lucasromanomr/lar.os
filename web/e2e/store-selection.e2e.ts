import { expect, test, type Page } from "@playwright/test";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };
import copy from "../src/i18n/store-selection.json" with { type: "json" };
import directory from "../src/apps/store/directory.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const names = { excalidraw: "Excalidraw", memos: "Memos", gitea: "Gitea", kuma: "Uptime Kuma", omni: "OmniTools" };
const source = { id: "laros.local", name: "LarOS", url: "", kind: "bundled", enabled: true, builtin: true, appCount: 5 };
const apps = Object.entries(names).map(([key, name]) => ({
  id: "laros--" + key, name, storeId: source.id, developer: name, category: "Productivity", systemAccess: false, runsHere: true,
  tagline: copy[key as keyof typeof copy].tagline[1], description: copy[key as keyof typeof copy].description[1],
  version: key === "excalidraw" ? "f7ee194addd6" : "1.0", architectures: ["arm64", "amd64"], webPort: 3001, updatedAt: null, releaseNotes: "",
  icon: `/images/store/${key}.png`, thumbnail: `/images/store/${key}.webp`,
  screenshots: [`/images/store/${key}.webp`, `/images/store/${key}-2.webp`],
}));

async function openSelection(page: Page) {
  await mockAppLayoutApi(page);
  await page.route("**/api/v1/store**", (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path.endsWith("/sources")) return route.fulfill({ json: [source] });
    if (path.endsWith("/apps")) return route.fulfill({ json: apps });
    if (path.endsWith("/store")) return route.fulfill({ json: {
      recommended: [], featured: apps, recentlyUpdated: [], categories: [], appCount: apps.length, fetchedAt: null,
    } });
    return route.fulfill({ json: apps.find((app) => path.endsWith("/" + app.id)) });
  });
  await page.goto("/?open=store");
}

for (const viewport of [
  { width: 390, height: 844 }, { width: 768, height: 1024 },
  { width: 820, height: 1180 }, { width: 1440, height: 900 },
]) {
  test.describe(`Bundled store at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: viewport.width < 1000, isMobile: viewport.width < 640, locale: "pt-BR", reducedMotion: "reduce" });

    test("browses the offline selection, reference directory and guide", async ({ page }, info) => {
      await openSelection(page);
      await expect(page.getByRole("heading", { name: pt["apps.store.selection"] })).toBeVisible();
      const card = page.getByRole("button", { name: /Excalidraw/ }).first();
      await expect(card.locator("img")).toHaveJSProperty("complete", true);
      await page.screenshot({ path: info.outputPath("store.png") });
      await page.getByRole("button", { name: pt["apps.store.directory"], exact: true }).click();
      const sheet = page.getByRole("dialog", { name: pt["apps.store.directory.title"].replace("{count}", String(directory.apps.length)) });
      await expect(sheet).toBeVisible();
      await sheet.getByRole("combobox").selectOption("photos");
      const guideName = pt["devices.phone.title"];
      await sheet.getByRole("button", { name: guideName }).click();
      const phoneGuide = page.getByRole("dialog", { name: guideName });
      await expect(phoneGuide.getByRole("switch")).toHaveCount(4);
      await phoneGuide.getByRole("switch").first().click();
      await expect(phoneGuide.getByRole("switch").first()).toBeChecked();
      await page.screenshot({ path: info.outputPath("phone-setup.png") });
      await phoneGuide.getByRole("button", { name: pt["common.close"] }).click();
      await sheet.getByRole("button", { name: pt["devices.albums.title"] }).click();
      const photos = page.getByRole("dialog", { name: pt["devices.albums.title"] });
      await photos.getByLabel(pt["devices.from"]).fill("2025-12-01");
      await photos.getByLabel(pt["devices.until"]).fill("2025-12-31");
      await expect(photos.getByLabel(pt["devices.query"], { exact: true })).toHaveValue('after:"2025-12-01" before:"2026-01-01"');
      await page.screenshot({ path: info.outputPath("photo-filter.png") });
      await photos.getByRole("button", { name: pt["common.close"] }).click();
      await sheet.getByRole("combobox").selectOption("media");
      await expect(sheet.getByText("Jellyfin", { exact: true })).toBeVisible();
      await expect(sheet.getByText("Immich", { exact: true })).toHaveCount(0);
      await page.screenshot({ path: info.outputPath("directory.png") });
      await sheet.getByPlaceholder(pt["apps.store.directory.search"]).fill("navidrome");
      await expect(sheet.getByRole("article")).toHaveCount(1);
      await expect(sheet.getByRole("link", { name: pt["apps.store.directory.latest"] })).toHaveAttribute("href", "https://github.com/navidrome/navidrome/releases/latest");
      await sheet.getByRole("button", { name: pt["common.close"] }).click();
      await card.click();
      const image = page.getByRole("button", { name: pt["apps.store.guide.laros--excalidraw.first"] });
      await expect(image).toBeVisible();
      const facts = page.locator("article header dl dd");
      await expect(facts).toHaveText([pt["apps.store.cat.productivity"], "f7ee194addd6", "arm64, amd64"]);
      await page.evaluate(() => document.fonts.ready);
      const lines = await facts.evaluateAll((values) => values.map((value) => {
        const range = document.createRange();
        range.selectNodeContents(value);
        return range.getClientRects().length;
      }));
      expect(lines).toEqual([1, 1, 1]);
      await page.screenshot({ path: info.outputPath("detail.png") });
      await image.click();
      const zoom = page.getByRole("button", { name: pt["apps.store.previewZoom"] });
      await zoom.click();
      await expect(zoom).toHaveAttribute("aria-pressed", "true");
      await page.keyboard.press("Escape");
      await expect(zoom).toHaveCount(0);
      const guide = page.getByText(pt["apps.store.guide.laros--excalidraw.storage"]);
      await guide.scrollIntoViewIfNeeded();
      await expect(guide).toBeVisible();
      await page.screenshot({ path: info.outputPath("guide.png") });
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(viewport.width + 1);
    });
  });
}
