import { expect, test } from "@playwright/test";
import { mockAppLayoutApi } from "./appLayoutApi";

for (const width of [390, 820, 1440]) {
  test.describe(`continuous corners at ${width}px`, () => {
    test.use({ viewport: { width, height: 900 }, hasTouch: width < 1000, reducedMotion: "reduce" });

    test("keeps rounded surfaces on the shared curve", async ({ page }, testInfo) => {
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      await page.goto("/?open=settings");
      const settings = page.getByRole("dialog", { name: "Settings", exact: true });
      const bar = settings.locator("header").first();
      const close = bar.getByRole("button", { name: "Close", exact: true });
      await expect(close).toBeVisible();
      await expect(bar).toHaveCSS("height", width < 1000 ? "52px" : "44px");
      await expect.poll(() => close.evaluate((button) => {
        const { x, y, width: w, height: h } = button.getBoundingClientRect();
        return [0.1, 0.5, 0.9].every((fraction) => button.contains(document.elementFromPoint(x + w / 2, y + h * fraction)));
      })).toBe(true);
      await page.getByRole("button", { name: "Backups", exact: true }).press("Enter");
      await expect(page.getByText("Household", { exact: true })).toBeVisible();
      const result = await page.evaluate(() => {
        const rounded = [...document.querySelectorAll<HTMLElement>("body *")].filter((el) => {
          if (!el.getClientRects().length) return false;
          const radius = getComputedStyle(el).borderTopLeftRadius;
          if (radius === "50%") {
            const rect = el.getBoundingClientRect();
            return Math.abs(rect.width - rect.height) > 1;
          }
          return radius.includes("px") && parseFloat(radius) > 0;
        });
        return {
          native: CSS.supports("corner-shape", "squircle"),
          count: rounded.length,
          arcs: rounded.filter((el) => !["squircle", "superellipse(2)"].includes(getComputedStyle(el).getPropertyValue("corner-top-left-shape")))
            .map((el) => el.className),
        };
      });
      expect(result.count).toBeGreaterThan(2);
      if (result.native) expect(result.arcs).toEqual([]);
      await page.screenshot({ path: testInfo.outputPath("corners.png") });

      await page.getByRole("button", { name: "New backup", exact: true }).click();
      const dialog = page.getByRole("dialog", { name: "New backup" });
      const first = dialog.getByRole("textbox").first();
      await expect(first).toBeVisible();
      // The compact dialog and full sheet both keep the title clear of the form.
      const title = dialog.getByRole("heading", { name: "New backup" });
      await expect(title).toBeVisible();
      const spacing = await dialog.evaluate((el) => {
        const heading = el.querySelector("h2")?.getBoundingClientRect();
        if (!heading) throw new Error("Missing dialog title");
        const header = el.querySelector("header")?.getBoundingClientRect();
        return { top: heading.top - el.getBoundingClientRect().top, height: header?.height };
      });
      expect(spacing.top).toBeLessThanOrEqual(20);
      if (spacing.height) expect(spacing.height).toBeLessThanOrEqual(width < 1000 ? 54 : 46);
      await page.screenshot({ path: testInfo.outputPath("header.png") });
      for (const density of ["smallest", "default", "large"]) {
        await page.evaluate((value) => { document.documentElement.dataset.density = value; }, density);
        const issues = await dialog.evaluate((el, touch) => {
          const inputs = el.querySelectorAll<HTMLElement>("input:not([type=hidden]), select, textarea, [role=radio]");
          return [...inputs].filter((input) => {
            const rect = input.getBoundingClientRect();
            if (!rect.width) return false;
            const bounds = el.getBoundingClientRect();
            return rect.left < bounds.left || rect.right > bounds.right
              || (touch && (rect.height < 44 || rect.width < 44));
          }).map((input) => input.outerHTML.slice(0, 96));
        }, width < 1000);
        expect(issues, density).toEqual([]);
      }
    });
  });
}
