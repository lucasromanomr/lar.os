import { expect as baseExpect, test } from "@playwright/test";
import pt from "../src/i18n/pt-BR.json" with { type: "json" };
import { mockAppLayoutApi } from "./appLayoutApi";

const expect = baseExpect.configure({ timeout: 15_000 });
for (const width of [390, 820, 1440]) {
  test.describe(`External volume archive at ${width}px`, () => {
    test.use({ viewport: { width, height: 900 }, hasTouch: width < 1000, locale: "pt-BR", reducedMotion: "reduce" });
    test("schedules a verified copy and opens the destination for review", async ({ page }, info) => {
      test.setTimeout(90_000);
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/automations", (route) => route.fulfill({
        json: route.request().method() === "GET" ? [] : { id: 3, enabled: true, last: null, ...route.request().postDataJSON() },
      }));
      await page.route("**/api/v1/automations/3/run", (route) => route.fulfill({ json: { at: new Date().toISOString(), error: null } }));
      await page.route("**/api/v1/disks", (route) => route.fulfill({ json: { disks: [
        { transport: "usb", system: false, partitions: [{ fsType: "ext4", uuid: "ab-12", mountPoint: "/DATA/Volumes/USB" }] },
      ] } }));
      await page.route("**/api/v1/files/list?**", (route) => {
        const path = new URL(route.request().url()).searchParams.get("path");
        const entries = path === "" ? ["Media"] : path === "Media" ? ["Media/Events"] : [];
        return route.fulfill({ json: { path, entries: entries.map((entry) => ({ path: entry, kind: "dir" })) } });
      });
      await page.goto("/?open=settings");
      const settings = page.getByRole("dialog", { name: pt["apps.settings"] });
      const search = settings.getByRole("searchbox", { name: pt["settings.search.placeholder"] });
      await search.fill(pt["settings.automations"]);
      await search.press("Enter");
      await settings.getByRole("button", { name: pt["settings.automations.add"] }).click();
      const modal = page.getByRole("dialog", { name: pt["settings.automations.add"] });
      await modal.getByLabel(pt["settings.automations.name"], { exact: true }).fill("Events");
      await modal.getByLabel(pt["settings.automations.then"]).selectOption("archive");
      const source = modal.getByLabel(pt["settings.automations.archive.source"]);
      await source.selectOption("Media");
      await source.selectOption("Media/Events");
      await modal.getByLabel(pt["settings.automations.archive.disk"]).selectOption("ab-12");
      const save = modal.getByRole("button", { name: pt["settings.automations.save"] });
      await expect(save).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: info.outputPath("schedule.png") });
      await save.click();
      await settings.getByRole("button", { name: pt["settings.automations.run"] }).click();
      const review = settings.getByRole("button", { name: pt["settings.automations.archive.review"] });
      await expect(review).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: info.outputPath("review.png") });
      const destination = page.waitForRequest((req) =>
        new URL(req.url()).searchParams.get("path") === "Volumes/USB/LarOS Archive/Media/Events");
      await review.click();
      await destination;
    });
  });
}
