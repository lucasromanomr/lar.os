import { expect, test } from "@playwright/test";
import { mockAppLayoutApi } from "./appLayoutApi";

for (const width of [390, 820, 1440]) {
  test.describe(`Switch at ${width}px`, () => {
    test.use({ viewport: { width, height: 900 }, hasTouch: width < 1000, reducedMotion: "reduce" });

    test("keeps the round thumb inset at both ends and while pressed", async ({ page }, testInfo) => {
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      await page.goto("/?open=settings");
      const settings = page.getByRole("dialog", { name: "Settings", exact: true });
      await settings.getByRole("button", { name: "Files", exact: true }).click();
      const toggle = settings.getByRole("switch", { name: "Keep folders on top" });
      await expect(toggle).toBeChecked();
      await toggle.scrollIntoViewIfNeeded();
      const measure = () => toggle.evaluate((input) => {
        const track = getComputedStyle(input, "::before");
        const thumb = getComputedStyle(input, "::after");
        const transform = new DOMMatrixReadOnly(thumb.transform);
        const left = parseFloat(thumb.left) + transform.e;
        const size = parseFloat(thumb.width) * transform.a;
        return {
          shape: track.getPropertyValue("corner-top-left-shape"),
          target: input.getBoundingClientRect().height,
          inset: (parseFloat(track.height) - parseFloat(thumb.height)) / 2,
          left, right: parseFloat(track.width) - left - size,
          size, height: parseFloat(thumb.height), radius: thumb.borderRadius,
          focus: track.outlineStyle,
        };
      });
      const on = await measure();
      expect(on.target).toBeGreaterThanOrEqual(width < 1000 ? 44 : 24);
      expect(on).toMatchObject({ inset: 2, right: 2, size: on.height, radius: "50%" });
      if (await page.evaluate(() => CSS.supports("corner-shape", "superellipse(1.2)"))) {
        expect(on.shape).toBe("superellipse(1.2)");
      }
      await page.screenshot({ path: testInfo.outputPath("switches.png") });
      await toggle.hover();
      await page.mouse.down();
      await expect.poll(async () => (await measure()).size).toBeGreaterThan(on.size);
      expect((await measure()).right).toBeCloseTo(on.inset);
      await page.mouse.up();
      await expect(toggle).not.toBeChecked();
      await expect.poll(measure).toMatchObject({ left: on.inset, right: on.left, size: on.height });
      await toggle.press("Space");
      await expect(toggle).toBeChecked();
      await expect(toggle).toHaveCSS("outline-style", "none");
      await expect.poll(measure).toMatchObject({ focus: "solid", right: on.inset });
      if (width < 1000) {
        await toggle.tap({ position: { x: 10, y: 2 } });
        await expect(toggle).not.toBeChecked();
      }
    });
  });
}
