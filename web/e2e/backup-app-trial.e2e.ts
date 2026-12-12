import { expect, test } from "@playwright/test";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

for (const width of [390, 820, 1440]) {
  test.describe(`startup test at ${width}px`, () => {
    test.use({ viewport: { width, height: 844 }, hasTouch: width < 1000, isMobile: width < 640, locale: "pt-BR", reducedMotion: "reduce" });

    test("confirms the copy and explains a skipped check", async ({ page }, info) => {
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      await page.route("**/api/v1/backups/plans/1/replica", (route) => route.fulfill({ body: "null", contentType: "application/json" }));
      await page.route("**/api/v1/backups/plans/1/snapshots", (route) => route.fulfill({ json: [{
        id: "abcdef0123456789", subject: { kind: "app", name: "laros--memos" }, time: "2026-12-12T11:00:00Z",
        paths: ["/DATA/AppData/laros--memos/data"], sizeBytes: 2 * 1024 * 1024,
      }] }));
      let started = false;
      await page.route("**/api/v1/backups/plans/1/snapshots/abcdef0123456789/test-app", (route) => {
        started = true;
        return route.fulfill({ status: 409, json: { code: "backup_trial_isolation" } });
      });
      await page.goto("/?open=settings");
      await page.getByRole("button", { name: pt["settings.backups"], exact: true }).press("Enter");
      await page.getByText("Household", { exact: true }).click();
      await page.getByRole("button", { name: /memos/i }).press("Enter");
      const title = pt["settings.backups.trial.title"];
      await page.getByRole("menuitem", { name: title }).click();
      const dialog = page.getByRole("dialog", { name: title });
      const start = dialog.getByRole("button", { name: pt["settings.backups.trial.start"] });
      await expect(start).toBeInViewport({ ratio: 1 });
      expect(started).toBe(false);
      await page.screenshot({ path: info.outputPath(`confirm-${width}.png`), animations: "disabled" });
      await start.click();
      await expect(dialog.getByRole("alert")).toHaveText(pt["errors.backupTrialIsolation"]);
      expect(await dialog.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
      await expect(dialog.getByRole("button", { name: pt["common.retry"] })).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: info.outputPath(`skipped-${width}.png`), animations: "disabled" });
    });
  });
}
