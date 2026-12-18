import { expect as baseExpect, test } from "@playwright/test";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const expect = baseExpect.configure({ timeout: 15_000 });

for (const width of [390, 820, 1440]) {
  const touch = width < 1000;
  test.describe(`File selection at ${width}px`, () => {
    test.use({ viewport: { width, height: 850 }, hasTouch: touch, isMobile: width === 390, locale: "pt-BR", reducedMotion: "reduce" });

    test("totals visible files and offers manual path copying without clipboard access", async ({ page }, info) => {
      test.setTimeout(60_000);
      await mockAppLayoutApi(page);
      await page.addInitScript(() => Object.defineProperty(navigator, "clipboard", { value: undefined }));
      const entries = ["a b.txt", "c.txt"].map((name) => ({
        name, path: name, kind: "file", sizeBytes: 2048, modified: "2026-12-01T12:00:00Z",
      }));
      await page.route("**/api/v1/files/list**", (route) => route.fulfill({ json: { path: "", entries } }));
      await page.goto("/?open=files");
      const files = page.getByRole("dialog", { name: pt["apps.files"] });
      const action = (name: string) => files.getByRole("button", { name, exact: true });
      const first = files.locator('[data-path="a b.txt"]');
      const second = files.locator('[data-path="c.txt"]');
      await expect(first).toBeVisible();
      if (touch) {
        await action(pt["files.more"]).tap();
        await page.getByRole("menuitem", { name: pt["files.selection.start"] }).tap();
        await first.tap();
        await second.tap();
      } else {
        await first.click();
        await second.click({ modifiers: ["Control"] });
      }
      await expect(first).toHaveAttribute("aria-pressed", "true");
      await expect(second).toHaveAttribute("aria-pressed", "true");
      await expect(files.getByRole("status").filter({ hasText: "4 KB" })).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: info.outputPath("selection.png") });
      if (touch) await action(pt["files.selection.actions"]).tap();
      else await first.press("Shift+F10");
      await page.getByRole("menuitem", { name: pt["files.selection.copyMany"], exact: true }).click();
      const dialog = page.getByRole("dialog", { name: pt["files.selection.paths"] });
      await expect(dialog.getByRole("textbox")).toHaveValue("a b.txt\nc.txt");
      await page.screenshot({ path: info.outputPath("manual-copy.png") });
      await dialog.getByRole("button", { name: pt["common.close"] }).click();
      if (touch) {
        await action(pt["files.selection.done"]).tap();
        await expect(first).toHaveAttribute("aria-pressed", "false");
      }
    });
  });
}
