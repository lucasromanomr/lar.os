import { expect as playwrightExpect, type Locator, type Page, test } from "@playwright/test";
import ptBR from "../src/i18n/pt-BR.json" with { type: "json" };
import { backupFolder, mockAppLayoutApi } from "./appLayoutApi";

const expect = playwrightExpect.configure({ timeout: 15_000 });

async function openApp(page: Page, id: string) {
  await mockAppLayoutApi(page);
  await page.goto(`/?open=${id}`);
}

async function expectTouchTarget(control: Locator) {
  await expect(control).toBeVisible();
  const size = await control.boundingBox();
  expect(size?.height).toBeGreaterThanOrEqual(44);
  expect(size?.width).toBeGreaterThanOrEqual(44);
}

async function expectReadableBackupDestination(page: Page) {
  await openApp(page, "settings");
  await page.getByRole("button", { name: "Backups", exact: true }).press("Enter");
  const subtitle = page.getByText(backupFolder, { exact: false });
  await expect(subtitle).toBeVisible();
  const { available, actual, lines } = await subtitle.evaluate((element) => {
    const text = document.createRange();
    text.selectNodeContents(element);
    return { available: element.clientWidth, actual: element.scrollWidth, lines: text.getClientRects().length };
  });
  expect(actual).toBeLessThanOrEqual(available + 1);
  expect(lines).toBeGreaterThan(1);
}

async function expectAttentionRow(page: Page) {
  const storage = page.getByRole("listitem").filter({ hasText: "/mnt/archive" });
  const badge = storage.getByText(ptBR["monitor.level.warning"], { exact: true });
  const chevron = storage.locator("svg");
  await expect(badge).toBeVisible();
  await chevron.scrollIntoViewIfNeeded();
  const statusBounds = await badge.boundingBox();
  const arrowBounds = await chevron.boundingBox();
  if (!statusBounds || !arrowBounds) throw new Error("Expected a visible status badge and chevron");
  const arrowCenterY = arrowBounds.y + arrowBounds.height / 2;
  expect(arrowBounds.x).toBeGreaterThanOrEqual(statusBounds.x + statusBounds.width);
  expect(Math.abs(arrowCenterY - (statusBounds.y + statusBounds.height / 2))).toBeLessThanOrEqual(1);

  await page.mouse.click(arrowBounds.x + arrowBounds.width / 2, arrowCenterY);
  const settings = page.getByRole("dialog", { name: ptBR["apps.settings"] });
  await expect(settings.getByRole("heading", { name: ptBR["settings.storage"], exact: true })).toBeVisible();
}

const viewports = [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }];
const monitorSections = ["monitor.tab.overview", "monitor.tab.apps", "monitor.processes", "monitor.disks"] as const;

for (const viewport of viewports) {
  const phone = viewport.width === 390;
  const hasTouch = viewport.width < 1000;
  test.describe(`Monitor at ${viewport.width}px`, () => {
    test.use({ viewport, hasTouch, isMobile: phone, locale: "pt-BR", reducedMotion: "reduce" });

    test("keeps every section visible and changes sections by keyboard", async ({ page }) => {
      await openApp(page, "monitor");
      await expect(page.getByRole("heading", { name: ptBR["monitor.attention.title"] })).toBeVisible();
      const sections = page.getByRole("radiogroup", { name: ptBR["apps.monitor"], exact: true });
      for (const key of monitorSections) {
        const section = sections.getByRole("radio", { name: ptBR[key], exact: true });
        await expect(section).toBeInViewport({ ratio: 1 });
        if (hasTouch) await expectTouchTarget(section);
      }

      const diskTab = sections.getByRole("radio", { name: ptBR["monitor.disks"] });
      await sections.getByRole("radio", { name: ptBR["monitor.tab.overview"] }).press("End");
      await expect(diskTab).toBeChecked();
      await expect(diskTab).toBeFocused();
      await expect(page.getByText("/mnt/archive", { exact: true })).toBeVisible();
      if (phone) {
        await diskTab.press("Home");
        await expectAttentionRow(page);
      }
    });
  });
}

test.describe("app controls on a touch phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, reducedMotion: "reduce" });

  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem("lar.density", "smallest"));
  });

  test("keeps the Files toolbar usable at the smallest density", async ({ page }) => {
    await openApp(page, "files");
    const files = page.getByRole("dialog", { name: "Files" });
    await expect(files.getByRole("button", { name: "Documents", exact: true })).toBeVisible();
    const more = files.getByRole("button", { name: "More", exact: true });
    const upload = files.getByRole("button", { name: "Upload", exact: true });
    await expectTouchTarget(more);
    await expect(more).toBeInViewport({ ratio: 1 });
    await expectTouchTarget(upload);
    await expect(upload).toBeInViewport({ ratio: 1 });
    await more.press("Enter");
    await expect(page.getByRole("menu")).toBeVisible();
  });

  test("keeps Store category and install actions large enough to tap", async ({ page }) => {
    await openApp(page, "store");
    await expect(page.getByRole("heading", { name: "Discover" })).toBeVisible();
    const allApps = page.getByRole("button", { name: "All apps", exact: true });
    const install = page.getByRole("button", { name: "Install", exact: true });
    await expectTouchTarget(allApps);
    await expectTouchTarget(install);
    await expect(install).toBeInViewport({ ratio: 1 });
  });

  test("reads the full backup destination with the plan menu in reach", async ({ page }) => {
    await expectReadableBackupDestination(page);
    const more = page.getByRole("button", { name: "More for Household" });
    await expectTouchTarget(more);
    await more.click();
    await expect(page.getByRole("menuitem", { name: "Back up now" })).toBeVisible();
  });
});

test.describe("Settings at 820px", () => {
  test.use({ viewport: { width: 820, height: 1180 }, hasTouch: true, reducedMotion: "reduce" });

  test("keeps the full backup destination readable beside the sidebar", async ({ page }) => {
    await expectReadableBackupDestination(page);
  });
});
