import { expect as baseExpect, test } from "@playwright/test";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const expect = baseExpect.configure({ timeout: 15_000 });
const token = "z".repeat(43);
const limits = { perFile: 100 * 1024 ** 2, expiresAt: 1_999_999_999 };
const request = { ...limits, id: 1, total: 1024 ** 3, used: 0, received: 0, active: true, folder: "Inbox-e945c81049dd9380" };

for (const viewport of [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }]) {
  test.describe(`Private file request at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch: viewport.width < 1000, isMobile: viewport.width === 390, locale: "pt-BR", reducedMotion: "reduce" });
    test("creates an upload link and lets a visitor send a file", async ({ page }, testInfo) => {
      test.setTimeout(90_000);
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/file-requests", (route) => route.fulfill({
        json: route.request().method() === "GET" ? [] : { request, urlPath: `/request#${token}` },
      }));
      await page.goto("/?open=files");
      const files = page.getByRole("dialog", { name: pt["apps.files"] });
      if (viewport.width === 390) await files.getByRole("button", { name: pt["common.showSidebar"], exact: true }).click();
      await files.getByRole("button", { name: pt["fileRequests.title"], exact: true }).click();
      const sheet = page.getByRole("dialog", { name: pt["fileRequests.title"] });
      const create = sheet.getByRole("button", { name: pt["fileRequests.create"] });
      await expect(create).toBeInViewport({ ratio: 1 });
      await create.click();
      await expect(sheet.getByRole("img", { name: pt["fileRequests.qr"] })).toBeVisible();
      await expect(sheet.getByRole("button", { name: pt["files.share.copy"] })).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: testInfo.outputPath("owner.png") });
      await page.route("**/api/public/file-requests", (route) => {
        expect(route.request().headers()["x-request-token"]).toBe(token);
        return route.request().method() === "GET" ? route.fulfill({ json: limits }) : route.fulfill({ status: 204 });
      });
      await page.goto(`/request#${token}`);
      await page.getByLabel(pt["fileRequests.choose"]).setInputFiles({ name: "ticket.pdf", mimeType: "application/pdf", buffer: Buffer.from("example") });
      await page.getByRole("button", { name: pt["fileRequests.send"] }).click();
      await expect(page.getByText(pt["fileRequests.sent"], { exact: true })).toBeVisible();
      await expect(page.getByText(request.folder)).toHaveCount(0);
      await page.screenshot({ path: testInfo.outputPath("guest.png") });
    });
  });
}
