import { expect, test } from "@playwright/test";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

for (const width of [390, 820, 1440]) {
  test.describe(`Shortcut actions at ${width}px`, () => {
    test.use({ viewport: { width, height: 840 }, locale: "pt-BR", hasTouch: width < 1000, reducedMotion: "reduce" });

    test("copies the resolved address, confirms removal and recovers from a failure", async ({ page, context, baseURL }, info) => {
      test.setTimeout(75_000);
      const label = "Music room";
      const url = "http://localhost:8096/library?view=grid#music";
      const link = { id: 23, title: label, url, icon: "glyph", iconUrl: null, createdAt: "2026-12-12T00:00:00Z" };
      if (!baseURL) throw new Error("Missing test server address");
      const address = new URL(url);
      address.hostname = new URL(baseURL).hostname;
      let attempts = 0;
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/links", (route) => route.fulfill({ json: [link] }));
      await page.route("**/api/v1/links/23", (route) => {
        expect(route.request().method()).toBe("DELETE");
        return ++attempts === 1 ? route.fulfill({ status: 503, json: {} }) : route.fulfill({ status: 204 });
      });
      await page.route("**/api/v1/desktop/layout**", (route) => route.fulfill({ json: { items: [] } }));
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      if (width === 390) {
        await page.addInitScript(() => Object.defineProperty(navigator, "clipboard", { value: undefined }));
      } else {
        await context.grantPermissions(["clipboard-read", "clipboard-write"]);
      }
      await page.goto("/");
      const tile = width === 1440
        ? page.getByRole("group", { name: pt["desktop.icons"] }).getByRole("button", { name: label })
        : page.getByText(label, { exact: true }).first();
      const choose = async (name: string) => {
        await tile.click({ button: "right" });
        await page.getByRole("menuitem", { name, exact: true }).click();
      };
      await choose(pt["links.copy"]);
      if (width === 390) {
        const fallback = page.getByRole("dialog", { name: pt["links.copy"] });
        await expect(fallback.getByRole("textbox")).toHaveValue(address.href);
        await fallback.getByRole("button", { name: pt["common.close"] }).click();
      } else {
        await expect(page.getByText(pt["links.copied"], { exact: true }).first()).toBeVisible();
        expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(address.href);
      }
      await choose(pt["links.remove"]);
      const dialog = page.getByRole("dialog", { name: new RegExp(label) });
      await dialog.getByRole("button", { name: pt["common.cancel"] }).click();
      expect(attempts).toBe(0);
      await choose(pt["links.remove"]);
      const remove = dialog.getByRole("button", { name: pt["links.remove"] });
      await remove.click();
      await expect(dialog.getByRole("alert")).toHaveText(pt["links.removeFailed"]);
      await expect(remove).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: info.outputPath("retry.png") });
      await remove.click();
      await expect(dialog).toHaveCount(0);
      await expect(tile).toHaveCount(0);
      await expect(page.getByText(pt["links.removed"], { exact: true }).first()).toBeVisible();
      expect(attempts).toBe(2);
    });
  });
}
