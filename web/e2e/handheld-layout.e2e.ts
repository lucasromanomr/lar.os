import { expect, type Locator, type Page, test } from "@playwright/test";

import { metrics } from "./appLayoutApi";

const apps = ["files", "store", "installed", "monitor", "settings", "terminal", "about", "vms"];

test.use({ hasTouch: true, isMobile: true, reducedMotion: "reduce" });

async function openHome(page: Page, density: string, iconSize: string) {
  await page.addInitScript((preferences) => {
    localStorage.setItem("lar.density", preferences.density);
    localStorage.setItem("lar.iconSize", preferences.iconSize);
    localStorage.setItem("lar.dockIconSize", preferences.iconSize);
    localStorage.setItem("lar.home", JSON.stringify({
      apps: [],
      dock: preferences.apps,
      widgets: ["storage", "system", "network"].map((kind) => ({ id: kind, kind })),
    }));
  }, { density, iconSize, apps });
  await page.route("**/api/**", async (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path === "/api/v1/system/metrics") return route.fulfill({ json: metrics });
    if (path === "/api/v1/account/approvals") return route.fulfill({ json: [] });
    if (path === "/api/v1/auth/status") {
      return route.fulfill({ json: { setupRequired: false, user: { username: "lar-owner", role: "admin" } } });
    }
    return route.fulfill({ status: 404, json: { code: "not_found" } });
  });
  await page.goto("/");
  const dock = page.getByRole("navigation", { name: "Dock", exact: true });
  await expect(dock).toBeVisible();
  return dock;
}

async function expectDockFits(dock: Locator, count: number, insets = { left: 0, right: 0, bottom: 0 }) {
  const buttons = dock.getByRole("button");
  await expect(buttons).toHaveCount(count);
  await expect.poll(() => dock.evaluate((nav, safe) => {
    const bounds = nav.getBoundingClientRect();
    const targets = [...nav.querySelectorAll("button")].map((button) => button.getBoundingClientRect());
    return bounds.left >= safe.left
      && bounds.right <= innerWidth - safe.right
      && bounds.bottom <= innerHeight - safe.bottom
      && targets.every((button, index) => button.width >= 44
        && button.height >= 44
        && button.left >= bounds.left
        && button.right <= bounds.right
        && button.top >= bounds.top
        && button.bottom <= bounds.bottom
        && button.left >= (targets[index - 1]?.right ?? 0));
  }, insets)).toBe(true);
}

test("contains large home and Dock icons on a narrow phone", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  const dock = await openHome(page, "large", "xlarge");
  await expectDockFits(dock, 4);
  await expect(page.locator('[data-home-item="app:settings"]').getByRole("button", { name: "Settings" })).toBeVisible();
  await expect.poll(() => page.locator('[data-home-item^="app:"]').evaluateAll((cells) => cells.every((cell) => {
    const slot = cell.getBoundingClientRect();
    const icon = cell.querySelector("button > span")?.getBoundingClientRect();
    return icon !== undefined && icon.left >= slot.left - 1 && icon.right <= slot.right + 1;
  }))).toBe(true);
});

test("keeps compact Dock buttons finger-sized and fits shorter widgets on a 390px phone", async ({ page }, testInfo) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const dock = await openHome(page, "smallest", "xsmall");
  await expectDockFits(dock, 4);
  const storage = page.locator('[data-home-item="widget:storage"]');
  const system = page.locator('[data-home-item="widget:system"]');
  await expect(storage).toBeInViewport({ ratio: 1 });
  await expect(system).toBeInViewport({ ratio: 1 });
  await expect(storage.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "84");
  await expect((await storage.boundingBox())?.y).toEqual((await system.boundingBox())?.y);
  const network = page.locator('[data-home-item="widget:network"]');
  for (const item of [storage, system, network]) {
    const box = await item.boundingBox();
    expect(box?.height).toBeLessThan(180);
    await expect(item.getByRole("region")).toBeVisible();
    expect(await item.evaluate((cell) => cell.scrollHeight <= cell.clientHeight + 1)).toBe(true);
  }
  await page.screenshot({ path: testInfo.outputPath("compact-widgets.png") });
});

test("keeps the Dock above the safe area after rotation and scrolls short pages by keyboard", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  const dock = await openHome(page, "large", "xlarge");
  await page.setViewportSize({ width: 568, height: 320 });
  await page.addStyleTag({ content: ":root { --safe-left: 44px; --safe-right: 44px; --safe-bottom: 21px; }" });
  await expectDockFits(dock, 4, { left: 44, right: 44, bottom: 21 });
  const pager = page.getByRole("region", { name: "Apps", exact: true });
  const first = pager.getByRole("group", { name: /^Page 1 of / });
  await expect(first).toHaveAttribute("tabindex", "0");
  await first.focus();
  await page.keyboard.press("PageDown");
  await expect.poll(() => first.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
  await expect(first.getByRole("button", { name: "Settings", exact: true })).toBeInViewport();
  const next = page.getByRole("button", { name: /^Page 2 of / });
  await next.focus();
  await page.keyboard.press("Enter");
  await expect(next).toHaveAttribute("aria-current", "true");
  const second = pager.getByRole("group", { name: /^Page 2 of / });
  await expect(second).toHaveAttribute("tabindex", "0");
  await expectDockFits(dock, 4, { left: 44, right: 44, bottom: 21 });
});

test("fits eight large Dock icons in an inset tablet view", async ({ page }) => {
  await page.setViewportSize({ width: 820, height: 570 });
  const dock = await openHome(page, "large", "xlarge");
  await page.addStyleTag({ content: ":root { --safe-left: 44px; --safe-right: 44px; --safe-bottom: 21px; }" });
  await expectDockFits(dock, 8, { left: 44, right: 44, bottom: 21 });
  const storage = page.locator('[data-home-item="widget:storage"]');
  await expect(storage).toBeVisible();
  expect((await storage.boundingBox())?.height).toBeGreaterThan(185);
});
