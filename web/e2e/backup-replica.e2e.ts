import { expect, test } from "@playwright/test";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

for (const viewport of [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }]) {
  test.describe(`Drive backup at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: viewport.width < 1000, isMobile: viewport.width < 640, locale: "pt-BR", reducedMotion: "reduce" });

    test("keeps the recovery path readable and retries only the remote copy", async ({ page }, info) => {
      await mockAppLayoutApi(page);
      const folder = "LarOS Backups/replica-0123456789abcdef0123456789abcdef";
      const calls: string[] = [];
      await page.route("**/api/v1/backups/plans/1/snapshots", (route) => route.fulfill({ json: [] }));
      await page.route("**/api/v1/cloud-drives", (route) => route.fulfill({ json: {
        drives: [{ id: 4, name: "Family", readOnly: false, state: "connected", provider: "googleDrive" }],
      } }));
      await page.route("**/api/v1/backups/plans/1/replica**", (route) => {
        const request = route.request();
        if (request.method() === "GET") {
          if (!calls.length) return route.fulfill({ body: "null", contentType: "application/json" });
          return route.fulfill({ json: {
            driveId: 4, driveName: "Family", folder, keepLast: 3, missed: 0, sending: false,
            sent: calls.length === 1 ? 1 : 3, pending: calls.length === 1 ? 2 : 0,
            retryAt: calls.length === 1 ? "2026-12-12T11:00:00Z" : null, lastSent: "2026-12-12T10:30:00Z",
          } });
        }
        calls.push(request.method() + " " + new URL(request.url()).pathname);
        return route.fulfill({ status: 204 });
      });
      await page.goto("/?open=settings");
      await page.getByRole("button", { name: pt["settings.backups"], exact: true }).press("Enter");
      await page.getByText("Household", { exact: true }).click();
      await page.getByRole("button", { name: pt["settings.backups.replica.enable"], exact: true }).click();
      const dialog = page.getByRole("dialog", { name: pt["settings.backups.replica.title"] });
      await expect(dialog.getByRole("combobox")).toHaveValue("4");
      await page.screenshot({ path: info.outputPath("replica-settings.png") });
      await dialog.getByRole("button", { name: pt["common.save"] }).click();
      const path = page.getByText(folder, { exact: false });
      await path.scrollIntoViewIfNeeded();
      await expect(path).toBeVisible();
      expect(await path.evaluate((el) => el.getBoundingClientRect().right)).toBeLessThanOrEqual(viewport.width + 1);
      await page.screenshot({ path: info.outputPath("replica-status.png") });
      await page.getByRole("button", { name: pt["common.retry"], exact: true }).click();
      await expect(page.getByRole("button", { name: pt["common.retry"], exact: true })).toHaveCount(0);
      expect(calls).toEqual(["PUT /api/v1/backups/plans/1/replica", "POST /api/v1/backups/plans/1/replica/retry"]);
    });
  });
}
