import { expect, type Locator, test } from "@playwright/test";
import { mockAppLayoutApi } from "./appLayoutApi";

const profiles = [
  { width: 1440, height: 900, touch: false, phone: false },
  { width: 820, height: 1180, touch: true, phone: false },
  { width: 390, height: 844, touch: true, phone: true },
];

/** Read both keyframes in one browser task, even with near-zero durations. */
async function closeApp(close: Locator) {
  return close.evaluate(async (button) => {
    const frame = button.closest<HTMLElement>('[role="dialog"]');
    if (!frame) throw new Error("Missing app frame");
    const style = getComputedStyle(frame);
    const entry = style.animationName;
    const entryDuration = Number.parseFloat(style.animationDuration);
    (button as HTMLButtonElement).click();
    await Promise.resolve();
    const exit = style.animationName;
    const exitDuration = Number.parseFloat(style.animationDuration);
    const inert = frame.inert;
    return { entry, exit, entryDuration, exitDuration, inert };
  });
}

for (const { width, height, touch, phone } of profiles) {
  test.describe(`shell motion at ${width}px`, () => {
    test.use({ viewport: { width, height }, hasTouch: touch, isMobile: phone });
    test.beforeEach(async ({ page }) => {
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      await page.addInitScript(() => {
        localStorage.setItem("lar.desktop.dock", JSON.stringify(["files"]));
        localStorage.setItem("lar.home", JSON.stringify({ apps: [], dock: ["files"], widgets: [] }));
      });
      await page.goto("/");
    });

    test("exits cleanly with motion on, reduced by the OS or disabled in LarOS", async ({ page }) => {
      const files = page.getByRole("navigation", { name: "Dock" }).getByRole("button", { name: "Files", exact: true });
      const dialog = page.getByRole("dialog", { name: "Files", exact: true });
      for (const mode of ["on", "reduced", "off"]) {
        await page.emulateMedia({ reducedMotion: mode === "reduced" ? "reduce" : "no-preference" });
        if (mode === "off") await page.evaluate(() => { document.documentElement.dataset.motion = "off"; });
        if (touch) await files.tap();
        else await files.click();
        const motion = await closeApp(dialog.getByRole("button", { name: "Close", exact: true }).first());
        expect(motion.entry).not.toBe("none");
        expect(motion.exit).not.toBe("none");
        expect(motion.exit).not.toBe(motion.entry);
        expect(motion.entryDuration < 0.001).toBe(mode !== "on");
        expect(motion.exitDuration < 0.001).toBe(mode !== "on");
        expect(motion.inert).toBe(true);
        await expect(page.locator('[role="dialog"][data-leaving]')).toHaveCount(0);
        await expect(files).toBeFocused();
      }
    });

    test("the Dock can reopen the app while it is leaving", async ({ page }) => {
      const dock = page.getByRole("navigation", { name: "Dock" });
      await dock.getByRole("button", { name: "Files", exact: true }).click();
      const dialog = page.getByRole("dialog", { name: "Files", exact: true });
      const close = dialog.getByRole("button", { name: "Close", exact: true }).first();
      // Both clicks happen before a new frame, independent of the speed of the CI worker.
      const result = await close.evaluate(async (button) => {
        const frame = button.closest<HTMLElement>('[role="dialog"]');
        if (!frame) throw new Error("Missing app frame");
        (button as HTMLButtonElement).click();
        await Promise.resolve();
        const inert = frame.inert;
        const launch = document.querySelector<HTMLButtonElement>('nav[aria-label="Dock"] button[aria-label^="Files"]');
        if (!launch) throw new Error("Missing Files icon");
        const accessible = !launch.closest("[inert]");
        launch.click();
        await Promise.resolve();
        return { inert, accessible, reopened: frame.isConnected && !frame.inert };
      });
      expect(result).toEqual({ inert: true, accessible: true, reopened: true });
      await expect(dialog).toBeVisible();
      await expect.poll(() => dialog.evaluate((frame) => frame.contains(document.activeElement))).toBe(true);
    });
  });
}
