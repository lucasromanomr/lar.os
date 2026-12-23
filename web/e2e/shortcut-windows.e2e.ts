import { expect as baseExpect, test } from "@playwright/test";
import type { AppsOverviewDto } from "../src/api/generated/AppsOverviewDto";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const expect = baseExpect.configure({ timeout: 15_000 });
const link = { id: 18, title: "Portal", url: "https://portal.test/reader", icon: "glyph", iconUrl: null, createdAt: "2026-12-01T00:00:00Z" };

for (const width of [390, 820, 1440]) {
  test.describe(`Shortcut window at ${width}px`, () => {
    test.use({ viewport: { width, height: 860 }, locale: "pt-BR", hasTouch: width < 1000, reducedMotion: "reduce" });

    test("remembers the choice and opens a blocked page in an isolated browser context", async ({ page, context }, info) => {
      test.setTimeout(90_000);
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/links", (route) => route.fulfill({ json: [link] }));
      await page.route("**/api/v1/links/18", (route) => route.fulfill({ json: link }));
      await page.route("**/api/v1/desktop/layout**", (route) => route.fulfill({ json: { items: [] } }));
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      await context.route(link.url, (route) => route.fulfill({
        contentType: "text/html", body: "<h1>Portal</h1>", headers: { "Content-Security-Policy": "frame-ancestors 'none'", "X-Frame-Options": "DENY" },
      }));
      await page.goto("/");
      const tile = width === 1440
        ? page.getByRole("group", { name: pt["desktop.icons"] }).getByRole("button", { name: link.title })
        : page.getByText(link.title, { exact: true }).first();
      await expect(tile).toBeVisible();
      await tile.click({ button: "right" });
      await page.getByRole("menuitem", { name: pt["links.edit"] }).click();
      const dialog = page.getByRole("dialog", { name: pt["links.edit"] });
      await dialog.getByLabel(pt["links.opening"]).selectOption("window");
      const visibility = dialog.getByRole("switch", { name: pt["webPage.addressBar"] });
      await expect(visibility).toBeChecked();
      await visibility.click();
      const save = dialog.getByRole("button", { name: pt["common.save"] });
      await expect(save).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: info.outputPath("preference.png") });
      await save.click();
      await expect(dialog).not.toBeVisible();
      await page.reload();
      await tile.click();
      const bar = page.getByRole("group", { name: pt["webPage.controls"] });
      const show = page.getByRole("button", { name: pt["webPage.addressBar"], exact: true });
      await expect(show).toBeInViewport({ ratio: 1 });
      await expect(bar).toHaveCount(0);
      const frame = page.locator('iframe[title="Portal"]');
      await expect(frame).toBeVisible();
      const before = await frame.elementHandle();
      const height = await frame.evaluate((node) => node.clientHeight);
      await page.screenshot({ path: info.outputPath("hidden.png") });
      await show.click();
      await expect(bar).toBeVisible();
      await expect(page.getByRole("button", { name: pt["webPage.hideAddressBar"] })).toHaveAttribute("aria-expanded", "true");
      expect(await frame.evaluate((node, prev) => node === prev, before)).toBe(true);
      expect(await frame.evaluate((node) => node.clientHeight)).toBeLessThan(height);
      const browser = bar.getByRole("button", { name: pt["webPage.openInBrowser"] });
      await expect(browser).toBeInViewport({ ratio: 1 });
      await expect(bar.getByRole("button", { name: pt["webPage.openInTab"] })).toBeInViewport({ ratio: 1 });
      await expect(page.locator('iframe[title="Portal"]')).toBeVisible();
      await page.screenshot({ path: info.outputPath("window.png") });
      const newWindow = context.waitForEvent("page");
      await browser.click();
      const popup = await newWindow;
      await expect(popup.getByRole("heading", { name: link.title })).toBeVisible();
      expect(await popup.evaluate(() => [window.opener === null, document.referrer])).toEqual([true, ""]);
      await popup.close();
      await expect(browser).toBeVisible();
    });
  });
}

test.describe("Opening an installed service from a shortcut", () => {
  test.use({ viewport: { width: 1440, height: 900 }, locale: "pt-BR", reducedMotion: "reduce" });

  test("uses the listener only for the frame and preserves the original URL for the browser", async ({ page, context, baseURL }) => {
    if (!baseURL) throw new Error("A local test server is required");
    const host = new URL(baseURL).hostname;
    const path = "/books/42?view=two#page-3";
    const appUrl = `http://${host}:8096${path}`;
    const listener = `http://${host}:41000`;
    const apps: AppsOverviewDto = {
      dockerAvailable: true, otherContainers: [],
      apps: [{
        id: "reader", name: "Reader", icon: null, customName: false, customIcon: false, openInWindow: true,
        webPort: 8096, publicHost: null, webPath: "/", webScheme: "http", source: { kind: "custom" }, version: null,
        installedAt: link.createdAt, status: "running", presence: "running", progress: null, containers: [],
      }],
    };
    await mockAppLayoutApi(page);
    await page.route("**/api/v1/apps", (route) => route.fulfill({ json: apps }));
    await page.route("**/api/v1/apps/reader/frame", (route) => route.fulfill({ json: { port: 41000 } }));
    await page.route("**/api/v1/links", (route) => route.fulfill({ json: [{ ...link, url: appUrl }] }));
    await page.route("**/api/v1/desktop/layout**", (route) => route.fulfill({ json: { items: [] } }));
    await page.route(`${listener}/.lar/frame-check`, (route) => route.fulfill({ status: 204, headers: { "Access-Control-Allow-Origin": "*" } }));
    await page.route(`${listener}/books/**`, (route) => route.fulfill({ contentType: "text/html", body: "<h1>Chapter</h1>" }));
    await context.route(`http://${host}:8096/**`, (route) => route.fulfill({ contentType: "text/html", body: "<h1>Original</h1>" }));
    await page.goto("/");
    const tile = page.getByRole("group", { name: pt["desktop.icons"] }).getByRole("button", { name: link.title });
    await tile.click({ button: "right" });
    await page.getByRole("menuitem", { name: pt["links.once.window"] }).click();
    const frame = page.locator('iframe[title="Portal"]');
    await expect(frame).toHaveAttribute("src", listener + path);
    await expect(frame.contentFrame().getByRole("heading", { name: "Chapter" })).toBeVisible();
    const newWindow = context.waitForEvent("page");
    await page.getByRole("button", { name: pt["webPage.openInBrowser"] }).click();
    const popup = await newWindow;
    await expect(popup).toHaveURL(appUrl);
    await popup.close();
  });
});
