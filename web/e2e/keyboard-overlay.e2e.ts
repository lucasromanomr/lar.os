import { expect, test, type Page } from "@playwright/test";
import type { AppDto } from "../src/api/generated/AppDto";
import { mockAppLayoutApi } from "./appLayoutApi";
import { mockFirstRunApi } from "./firstRunApi";

test.use({ isMobile: true, hasTouch: true, reducedMotion: "reduce" });

async function visualHeight(page: Page, height: number | null) {
  await page.evaluate((value) => {
    const visual = window.visualViewport;
    if (!visual) throw new Error("Missing visual viewport");
    if (value === null) Reflect.deleteProperty(visual, "height");
    else Object.defineProperty(visual, "height", { configurable: true, value });
    visual.dispatchEvent(new Event("resize"));
  }, height);
}

async function afterPaint(page: Page) {
  await page.evaluate(() => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
}

for (const [width, height] of [[390, 844], [820, 844], [1024, 768]] as const) {
  test(`an installed app opened from its icon keeps its frame while typing at ${width}px`, async ({ page, baseURL }, info) => {
    test.setTimeout(60_000);
    const viewport = { width, height };
    if (width > height) await page.clock.install();
    await page.setViewportSize(viewport);
    const app: AppDto = {
      id: "reader", name: "Reader", icon: null, customName: false, customIcon: false, openInWindow: true,
      webPort: 8096, publicHost: null, webPath: "/", webScheme: "http", source: { kind: "custom" }, version: null,
      installedAt: "2026-12-01T00:00:00Z", status: "running", presence: "running", progress: null, containers: [],
    };
    if (!baseURL) throw new Error("Missing base URL");
    const listener = `http://${new URL(baseURL).hostname}:41000`;
    await mockAppLayoutApi(page);
    await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
    await page.addInitScript(() => {
      localStorage.setItem("lar.desktop.dock", JSON.stringify(["installed:reader", "files"]));
      localStorage.setItem("lar.home", JSON.stringify({ widgets: [], apps: [], pins: { "installed:reader": { page: 0, row: 0, col: 0 } } }));
    });
    await page.route("**/api/v1/apps", (route) => route.fulfill({ json: { dockerAvailable: true, otherContainers: [], apps: [app] } }));
    await page.route("**/api/v1/apps/reader/frame", (route) => route.fulfill({ json: { port: 41000 } }));
    await page.route(`${listener}/.lar/frame-check`, (route) => route.fulfill({ status: 204, headers: { "Access-Control-Allow-Origin": "*" } }));
    await page.route(`${listener}/`, (route) => route.fulfill({ contentType: "text/html", body: '<input aria-label="Search" style="font-size:16px">' }));
    await page.goto("/");
    await expect(page.locator('meta[name="viewport"]')).toHaveAttribute("content", /interactive-widget=resizes-visual/);
    const surface = width === 390 ? page.locator('[data-home-item="installed:reader"]') : page.getByRole("navigation", { name: "Dock" });
    await surface.getByRole("button", { name: "Reader" }).tap();
    const frame = page.locator('iframe[title="Reader"]');
    const search = frame.contentFrame().getByRole("textbox");
    await search.fill("my books");
    const original = await frame.elementHandle();
    const bounds = await frame.boundingBox();
    await expect(frame).toBeFocused();
    // Safari can reduce just the visual viewport and pan inside the focused frame.
    await visualHeight(page, 460);
    await afterPaint(page);
    expect(await frame.boundingBox()).toEqual(bounds);
    await visualHeight(page, null);
    // Also cover browsers that ignore the hint and resize the entire layout.
    if (width > height) {
      // The first frames of an animated keyboard are smaller than a toolbar.
      // Keep the simulated animation independent of the runner's rendering speed.
      await page.clock.pauseAt(new Date((await page.evaluate(() => Date.now())) + 2000));
      for (const step of [30, 90]) {
        await page.setViewportSize({ width, height: height - step });
        await expect.poll(() => page.evaluate(() => window.innerHeight)).toBe(height - step);
        await page.clock.runFor(48);
        expect(await frame.boundingBox()).toEqual(bounds);
      }
    }
    await page.setViewportSize({ width, height: 460 });
    if (width > height) await page.clock.resume();
    await expect.poll(() => page.evaluate(() => document.documentElement.style.getPropertyValue("--typing-height"))).toBe(height + "px");
    await afterPaint(page);
    await expect.poll(() => frame.boundingBox()).toEqual(bounds);
    await page.screenshot({ path: info.outputPath("keyboard.png") });
    await page.setViewportSize(viewport);
    await expect.poll(() => page.evaluate(() => document.documentElement.style.getPropertyValue("--typing-height"))).toBe("");
    await afterPaint(page);
    expect(await frame.boundingBox()).toEqual(bounds);
    await expect(search).toHaveValue("my books");
    expect(await frame.evaluate((node, old) => node === old, original)).toBe(true);
  });
}

test("the keyboard reveals a low field without shrinking the sign-up page", async ({ page }, info) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await mockFirstRunApi(page);
  await page.goto("/");
  const field = page.getByLabel("Confirm password");
  await field.tap();
  const original = await field.boundingBox();
  const main = page.locator(".centered-screen");
  const height = await main.evaluate((el) => el.clientHeight);
  await visualHeight(page, 394);
  await expect.poll(() => field.evaluate((el) => el.getBoundingClientRect().bottom)).toBeLessThanOrEqual(394);
  expect(await main.evaluate((el) => el.clientHeight)).toBe(height);
  await page.screenshot({ path: info.outputPath("field.png"), clip: { x: 0, y: 0, width: 390, height: 394 } });
  await visualHeight(page, 844);
  await expect.poll(() => field.boundingBox()).toEqual(original);
});
