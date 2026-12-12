import { type Locator, type Page, expect as playwrightExpect, test } from "@playwright/test";
import type { DesktopItemDto } from "../src/api/generated/DesktopItemDto";
import type { TailscaleStatusDto } from "../src/api/generated/TailscaleStatusDto";
import { mockFirstRunApi } from "./firstRunApi";

const expect = playwrightExpect.configure({ timeout: 15_000 });
const files = "app:sys.files";
const storage = "widget:storage";

async function mockDesktop(page: Page, items: DesktopItemDto[], state: TailscaleStatusDto["state"] = "running") {
  await mockFirstRunApi(page);
  await page.route("**/api/v1/auth/status", (route) => route.fulfill({
    json: { setupRequired: false, user: { username: "layout-owner", role: "admin" } },
  }));
  await page.route("**/api/v1/apps", (route) => route.fulfill({
    json: { dockerAvailable: true, apps: [], otherContainers: [] },
  }));
  await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
  const tailscale: TailscaleStatusDto = {
    state, authUrl: null, hostname: null, dnsName: null, ips: [], tailnet: null, httpsEnabled: false, peers: [],
  };
  await page.route("**/api/v1/tailscale/status", (route) => route.fulfill({ json: tailscale }));
  await page.route("**/api/v1/links", (route) => route.fulfill({
    json: [{ id: 1, title: "Manual", url: "https://example.com/", icon: "glyph", iconUrl: null, createdAt: "2026-01-01T00:00:00Z" }],
  }));
  const saves: DesktopItemDto[][] = [];
  await page.route("**/api/v1/desktop/layout", (route) => {
    if (route.request().method() === "PUT") {
      ({ items } = route.request().postDataJSON() as { items: DesktopItemDto[] });
      saves.push(items);
    }
    return route.fulfill({ json: { items } });
  });
  await page.addInitScript(() => {
    localStorage.setItem("lar.desktop.icons", JSON.stringify({ hidden: [], added: ["files", "store"] }));
    localStorage.setItem("lar.desktop.dock", JSON.stringify(["store", "installed", "files", "terminal", "monitor", "vms", "about", "settings"]));
    localStorage.setItem("lar.iconSize", "xlarge");
    localStorage.setItem("lar.dockIconSize", "xlarge");
    localStorage.setItem("lar.density", "large");
  });
  await page.emulateMedia({ reducedMotion: "reduce" });
  return saves;
}

const item = (page: Page, id: string) => page.locator(`[data-settle="${id}"]`);

async function box(locator: Locator) {
  // Even reduced motion can expose the first animation frame to a geometry read.
  await locator.evaluate(async (element) => {
    await Promise.allSettled(element.getAnimations().map((animation) => animation.finished));
  });
  const bounds = await locator.boundingBox();
  if (!bounds) throw new Error("Expected a visible desktop item");
  return bounds;
}

async function drag(page: Page, source: Locator, destination: Locator) {
  const from = await box(source);
  const to = await box(destination);
  await page.mouse.move(from.x + 10, from.y + 10);
  await page.mouse.down();
  await page.mouse.move(to.x + 10, to.y + 10, { steps: 8 });
  await page.mouse.up();
}

async function expectClearDesktop(page: Page) {
  const addLink = page.getByRole("button", { name: "Add link", exact: true });
  const icons = page.getByRole("group", { name: "Apps on the desktop" }).locator("[data-settle]");
  const widgets = page.getByRole("group", { name: "Widgets" }).locator("[data-settle]");
  const boxes = await Promise.all([addLink, ...await icons.all(), ...await widgets.all()].map(box));
  for (const [index, a] of boxes.entries()) {
    for (const b of boxes.slice(index + 1)) {
      const overlaps = a.x < b.x + b.width && b.x < a.x + a.width
        && a.y < b.y + b.height && b.y < a.y + a.height;
      expect(overlaps, `Desktop items overlap: ${JSON.stringify({ a, b })}`).toBe(false);
    }
  }
}

async function expectChromeFits(page: Page, width: number, height: number) {
  const dock = page.getByRole("navigation", { name: "Dock", exact: true });
  const server = page.getByRole("group", { name: "Server", exact: true });
  const clock = page.getByRole("button", { name: "Control Center", exact: true }).locator("..");
  const [bar, left, right] = await Promise.all([box(dock), box(server), box(clock)]);
  expect(bar.x).toBeGreaterThanOrEqual(0);
  expect(bar.x + bar.width).toBeLessThanOrEqual(width);
  expect(bar.y + bar.height).toBeLessThanOrEqual(height);
  expect(left.y).toBe(right.y);
  expect(left.height).toBe(right.height);
  expect(right.y).toBeLessThan(32);
  expect(left.x + left.width).toBeLessThan(right.x);
  expect(right.x + right.width).toBeLessThanOrEqual(width);
  return dock;
}

for (const viewport of [{ width: 820, height: 1180 }, { width: 1440, height: 900 }]) {
  test.describe(`${viewport.width}px desktop`, () => {
    test.use({ viewport, hasTouch: viewport.width === 820 });

    test("fits legacy positions without covering an icon or the add-link tile", async ({ page }, testInfo) => {
      await mockDesktop(page, [
        { id: files, x: 112, y: 76 },
        { id: storage, x: 112, y: 76 },
        { id: "widget:uptime", x: 16, y: 76 },
        { id: "link:1", x: 112, y: 76 },
      ], viewport.width === 820 ? "stopped" : "running");
      await page.goto("/");
      await expect(item(page, files)).toBeVisible();
      await expect(item(page, storage)).toBeVisible();
      await expect(page.getByRole("group", { name: "Apps on the desktop" }).locator("[data-settle]")).toHaveCount(3);
      await expectClearDesktop(page);
      const label = viewport.width === 820 ? "Tailscale: Turned off" : "Tailscale: Connected";
      const indicator = page.getByRole("button", { name: label, exact: true });
      await expect(indicator).toBeVisible();
      const dock = await expectChromeFits(page, viewport.width, viewport.height);
      await page.screenshot({ path: testInfo.outputPath("desktop-layout.png") });
      if (viewport.width === 820) {
        const list = dock.locator("ul");
        expect(await list.evaluate((element) => element.scrollWidth > element.clientWidth)).toBe(true);
        const lastApp = dock.getByRole("button", { name: "Settings", exact: true });
        await lastApp.focus();
        await expect.poll(() => list.evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
        await lastApp.press("Shift+F10");
        await expect(page.getByRole("menuitem", { name: "Open", exact: true })).toBeVisible();
        await page.keyboard.press("Escape");
      }
      await Promise.all([
        page.waitForRequest("**/api/v1/tailscale/settings"),
        indicator.click(),
      ]);
    });
  });
}

test("moves an icon or a widget around occupied space and saves only the dragged position", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const savedFile = { id: files, x: 208, y: 180 };
  const savedWidget = { id: storage, x: 768, y: 76 };
  const saves = await mockDesktop(page, [savedFile, savedWidget]);
  await page.goto("/");
  const widget = item(page, storage);
  const icon = item(page, files);
  await expect(widget).toBeVisible();
  await expect(icon).toBeVisible();
  const iconBefore = await box(icon);
  await drag(page, widget, icon);
  await expect.poll(() => saves.length).toBe(1);
  expect(saves.at(-1)?.find((position) => position.id === storage)).not.toEqual(savedWidget);
  expect(saves.at(-1)).toContainEqual(savedFile);
  expect(await box(icon)).toEqual(iconBefore);
  await expectClearDesktop(page);

  const widgetBefore = await box(widget);
  const widgetSavedAfterDrag = saves.at(-1)?.find((position) => position.id === storage);
  await drag(page, icon, item(page, "widget:network"));
  await expect.poll(() => saves.length).toBe(2);
  expect(saves.at(-1)?.find((position) => position.id === files)).not.toEqual(savedFile);
  expect(saves.at(-1)).toContainEqual(widgetSavedAfterDrag);
  expect(await box(widget)).toEqual(widgetBefore);
  await expectClearDesktop(page);
});
