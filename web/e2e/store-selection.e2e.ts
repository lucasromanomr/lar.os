import { expect, test, type Page, type TestInfo } from "@playwright/test";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };
import copy from "../src/i18n/store-selection.json" with { type: "json" };
import directory from "../src/apps/store/directory.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const names = { excalidraw: "Excalidraw", memos: "Memos", gitea: "Gitea", kuma: "Uptime Kuma", omni: "OmniTools" };
const source = { id: "laros.local", name: "LarOS", url: "", kind: "bundled", enabled: true, builtin: true, appCount: Object.keys(names).length + directory.apps.length };
const featured = Object.entries(names).map(([key, name]) => ({
  id: "laros--" + key, name, storeId: source.id, developer: name, category: "Productivity", systemAccess: false, runsHere: true,
  tagline: copy[key as keyof typeof copy].tagline[1], description: copy[key as keyof typeof copy].description[1],
  version: key === "excalidraw" ? "f7ee194addd6" : "1.0", architectures: ["arm64", "amd64"], webPort: 3001, updatedAt: null, releaseNotes: "",
  icon: `/images/store/${key}.png`, thumbnail: `/images/store/${key}.webp`,
  screenshots: [`/images/store/${key}.webp`, `/images/store/${key}-2.webp`],
}));

// Local image fixtures make sizing deterministic and keep CI independent of the publishers' servers.
const more = directory.apps.map(({ key, repo, name, category, tag }) => {
  const thumbnail = "data:image/svg+xml," + encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="720"><rect width="1200" height="720" fill="aliceblue"/><text x="80" y="360" font-size="56">${name}</text></svg>`,
  );
  return {
    id: "laros--" + key, name, storeId: source.id, developer: repo, category, systemAccess: false, runsHere: true,
    tagline: pt[("apps.store.directory.app." + repo) as keyof typeof pt], description: repo, version: tag, architectures: ["arm64", "amd64"],
    webPort: 4533, updatedAt: null, releaseNotes: "", icon: "", thumbnail, screenshots: [thumbnail],
  };
});
const apps = [...featured, ...more];

async function openSelection(page: Page) {
  await mockAppLayoutApi(page);
  await page.route("**/api/v1/store**", (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path.endsWith("/sources")) return route.fulfill({ json: [source] });
    if (path.endsWith("/apps")) return route.fulfill({ json: apps });
    if (path.endsWith("/store")) return route.fulfill({ json: {
      recommended: [], featured, recentlyUpdated: [], categories: [], appCount: apps.length, fetchedAt: null,
    } });
    return route.fulfill({ json: apps.find((app) => path.endsWith("/" + app.id)) });
  });
  await page.goto("/?open=store");
}

async function savedRecipe({ page }: { page: Page }, info: TestInfo) {
  await openSelection(page);
  await page.getByRole("button", { name: /Excalidraw/ }).first().click();
  const save = page.getByRole("button", { name: pt["apps.store.saved.add"], exact: true });
  await expect(save).toBeInViewport({ ratio: 1 });
  await save.press("Enter");
  const saved = page.getByRole("button", { name: pt["apps.store.saved.on"], exact: true });
  await expect(saved).toHaveAttribute("aria-pressed", "true");
  await page.goto("/?open=store");
  await page.getByRole("button", { name: pt["apps.store.saved"] + " 1", exact: true }).click();
  await expect(page.getByRole("listitem", { name: "Excalidraw" })).toBeVisible();
  await expect(page.getByRole("listitem", { name: "Memos" })).toHaveCount(0);
  await page.screenshot({ path: info.outputPath("saved.png") });
  await page.getByRole("button", { name: /Excalidraw/ }).first().click();
  await saved.click();
  await page.getByRole("button", { name: pt["common.back"], exact: true }).click();
  await expect(page.getByText(pt["apps.store.saved.empty"])).toBeVisible();
}

for (const viewport of [
  { width: 390, height: 844 }, { width: 768, height: 1024 },
  { width: 820, height: 1180 }, { width: 1440, height: 900 },
]) {
  test.describe(`Bundled store at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: viewport.width < 1000, isMobile: viewport.width < 640, locale: "pt-BR", reducedMotion: "reduce" });

    test("saves a built-in recipe, opens it after a reload and removes it without installing", savedRecipe);

    test("browses editorial picks and installable apps with working device guides", async ({ page }, info) => {
      await openSelection(page);
      await expect(page.getByRole("heading", { name: pt["apps.store.selection"] })).toBeVisible();
      const card = page.getByRole("button", { name: /Excalidraw/ }).first();
      await card.locator("img").first().evaluate((image: HTMLImageElement) => image.decode());
      if (viewport.width === 1440) {
        const second = page.getByRole("listitem", { name: "Memos" });
        await expect(second.getByRole("button", { name: pt["apps.store.get"] })).toBeInViewport({ ratio: 1 });
      }
      await page.screenshot({ path: info.outputPath("store.png") });
      await page.getByRole("button", { name: pt["apps.store.directory"], exact: true }).click();
      const catalog = page.getByRole("main").filter({ has: page.getByPlaceholder(pt["apps.store.directory.search"]) }).last();
      await expect(catalog.getByRole("heading", { name: pt["apps.store.directory.title"].replace("{count}", String(directory.apps.length)) })).toBeVisible();
      const search = catalog.getByPlaceholder(pt["apps.store.directory.search"]);
      const spareWidth = await search.evaluate((input: HTMLInputElement) => {
        const style = getComputedStyle(input);
        const context = document.createElement("canvas").getContext("2d");
        if (!context) throw new Error("Canvas unavailable");
        context.font = style.fontSize + " " + style.fontFamily;
        const available = input.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
        return available - context.measureText(input.placeholder).width;
      });
      expect(spareWidth).toBeGreaterThanOrEqual(0);
      await catalog.getByRole("combobox").selectOption("photos");
      const guideName = pt["devices.phone.title"];
      await catalog.getByRole("button", { name: guideName }).click();
      const phoneGuide = page.getByRole("dialog", { name: guideName });
      await expect(phoneGuide.getByRole("switch")).toHaveCount(4);
      await phoneGuide.getByRole("switch").first().click();
      await expect(phoneGuide.getByRole("switch").first()).toBeChecked();
      await page.screenshot({ path: info.outputPath("phone-setup.png") });
      await phoneGuide.getByRole("button", { name: pt["common.close"] }).click();
      await catalog.getByRole("button", { name: pt["devices.albums.title"] }).click();
      const photos = page.getByRole("dialog", { name: pt["devices.albums.title"] });
      await photos.getByLabel(pt["devices.from"]).fill("2025-12-01");
      await photos.getByLabel(pt["devices.until"]).fill("2025-12-31");
      await expect(photos.getByLabel(pt["devices.query"], { exact: true })).toHaveValue('after:"2025-12-01" before:"2026-01-01"');
      await page.screenshot({ path: info.outputPath("photo-filter.png") });
      await photos.getByRole("button", { name: pt["common.close"] }).click();
      await catalog.getByRole("combobox").scrollIntoViewIfNeeded();
      await catalog.getByRole("combobox").selectOption("media");
      await expect(catalog.getByText("Jellyfin", { exact: true })).toBeVisible();
      await expect(catalog.getByText("Immich", { exact: true })).toHaveCount(0);
      await expect(catalog.getByText("Jellyfin", { exact: true })).toBeInViewport();
      await page.screenshot({ path: info.outputPath("directory.png") });
      await catalog.getByPlaceholder(pt["apps.store.directory.search"]).fill("navidrome");
      const item = catalog.getByRole("listitem", { name: "Navidrome" });
      await expect(item.getByRole("button", { name: pt["apps.store.get"] })).toBeEnabled();
      const shot = item.locator("img").first();
      await expect(shot).toHaveCSS("object-fit", "contain");
      expect(await shot.evaluate((image) => image.getBoundingClientRect().width)).toBeGreaterThan(200);
      await item.getByRole("button", { name: /Navidrome/ }).press("Enter");
      await expect(page.getByRole("link", { name: pt["apps.store.directory.latest"] })).toHaveAttribute("href", "https://github.com/navidrome/navidrome/releases/latest");
      const back = page.getByRole("button", { name: pt["common.back"], exact: true });
      await back.click();
      await expect(catalog.getByPlaceholder(pt["apps.store.directory.search"])).toHaveValue("navidrome");
      await expect(catalog.getByRole("combobox")).toHaveValue("media");
      await back.click();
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
