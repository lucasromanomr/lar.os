import { expect, type Locator, test } from "@playwright/test";
import { mockAppLayoutApi } from "./appLayoutApi";

/** Seek the real animation in one task so the assertions do not depend on the CI frame rate. */
async function sample(button: Locator) {
  return button.evaluate(async (node) => {
    const frame = document.querySelector<HTMLElement>('[data-window="files"]');
    if (!frame) throw new Error("Missing Files window");
    const measure = () => {
      const { x, y, width, height } = frame.getBoundingClientRect();
      return { x, y, width, height, layout: frame.offsetWidth };
    };
    const before = measure();
    (node as HTMLButtonElement).click();
    await Promise.resolve();
    const animation = frame.getAnimations().find((a) => a.id.startsWith("window-"));
    if (!animation?.effect) throw new Error("Missing window motion after " + node.getAttribute("aria-label"));
    animation.pause();
    const duration = Number(animation.effect.getComputedTiming().duration);
    animation.currentTime = 0;
    const start = measure();
    animation.currentTime = duration * 0.35;
    const middle = measure();
    animation.currentTime = duration * 0.999;
    const end = measure();
    const inert = frame.inert;
    animation.finish();
    return { before, start, middle, end, inert, duration };
  });
}

for (const width of [820, 1440]) {
  test.describe(`Window movement at ${width}px`, () => {
    test.use({ viewport: { width, height: 900 }, hasTouch: width === 820, reducedMotion: "no-preference" });
    test.beforeEach(async ({ page }) => {
      await mockAppLayoutApi(page);
      await page.route("**/api/v1/account/approvals**", (route) => route.fulfill({ json: [] }));
      await page.addInitScript(() => localStorage.setItem("lar.fullscreenMaximize", "on"));
      await page.goto("/?open=files");
      const frame = page.locator('[data-window="files"]');
      await expect(frame).toBeVisible({ timeout: 15_000 });
      await frame.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
    });

    test("places the content once and travels in both directions between window, full screen and Dock", async ({ page }, info) => {
      const frame = page.locator('[data-window="files"]');
      const dock = page.locator('[data-dock-app="files"]');
      const titleAction = (name: string) => frame.getByRole("button", { name, exact: true }).first();
      const max = await sample(titleAction("Maximise"));
      expect(max.middle.width).toBeGreaterThan(max.before.width);
      expect(max.middle.width).toBeLessThan(max.end.width);
      expect(max.start.layout).toBe(max.end.layout);
      if (width === 820) await expect(frame).toHaveCSS("width", "820px");
      const back = await sample(titleAction("Restore"));
      expect(back.middle.width).toBeLessThan(max.end.width);
      expect(back.middle.width).toBeGreaterThan(max.before.width);
      expect(back.middle.layout).toBe(max.before.layout);
      await expect(frame).toHaveCSS("width", max.before.layout + "px");
      const down = await sample(titleAction("Minimise"));
      expect(down.inert).toBe(true);
      expect(down.middle.width).toBeLessThan(down.before.width);
      expect(down.middle.width).toBeGreaterThan(down.end.width);
      await expect(frame).toBeHidden();
      const target = await dock.boundingBox();
      if (!target) throw new Error("Missing Dock icon");
      expect(Math.abs(down.end.x + down.end.width / 2 - target.x - target.width / 2)).toBeLessThan(3);
      expect(Math.abs(down.end.y + down.end.height / 2 - target.y - target.height / 2)).toBeLessThan(3);
      const up = await sample(dock);
      // A fraction of a millisecond can still be seeked, but would disappear within a frame.
      for (const step of [max, back, down, up]) {
        expect(step.duration).toBeGreaterThanOrEqual(100);
        expect(step.duration).toBeLessThan(600);
      }
      expect(down.duration).toBeGreaterThan(up.duration);
      expect(up.start.width).toBeCloseTo(down.end.width, 0);
      expect(up.middle.width).toBeGreaterThan(up.start.width);
      expect(up.middle.width).toBeLessThan(up.end.width);
      expect(up.end.width).toBeCloseTo(max.before.width, 0);
      await expect(frame).toBeVisible();
      await page.screenshot({ path: info.outputPath("restored.png") });
    });

    test("reactivation interrupts minimisation and reduced motion leaves no pending flight", async ({ page }) => {
      const frame = page.locator('[data-window="files"]');
      const result = await frame.evaluate(async (el) => {
        if (!(el instanceof HTMLElement)) throw new Error("Missing window element");
        const dock = document.querySelector<HTMLButtonElement>('[data-dock-app="files"]');
        if (!dock) throw new Error("Missing Files icon");
        dock.click();
        await Promise.resolve();
        const inert = el.inert;
        dock.click();
        await Promise.resolve();
        return { inert, reopened: !el.inert && !el.hidden };
      });
      expect(result).toEqual({ inert: true, reopened: true });
      await expect.poll(() => frame.evaluate((el) => el.getAnimations().length)).toBe(0);
      for (const mode of ["reduced", "off"]) {
        await page.emulateMedia({ reducedMotion: mode === "reduced" ? "reduce" : "no-preference" });
        if (mode === "off") await page.evaluate(() => { document.documentElement.dataset.motion = "off"; });
        await page.keyboard.press("Control+Alt+ArrowUp");
        await expect(frame).toHaveAttribute("data-zone", "maximize");
        expect(await frame.evaluate((el) => el.getAnimations().some((a) => a.id.startsWith("window-")))).toBe(false);
        await frame.getByRole("button", { name: "Minimise", exact: true }).click();
        await expect(frame).toBeHidden();
        await page.locator('[data-dock-app="files"]').click();
        await expect(frame).toBeVisible();
        await page.keyboard.press("Control+Alt+ArrowDown");
        await expect(frame).not.toHaveAttribute("data-zone", "maximize");
      }
    });
  });
}

test("dragging, resizing and snapping preserve the last free rectangle", async ({ page }) => {
  test.setTimeout(60_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  await mockAppLayoutApi(page);
  await page.goto("/?open=files");
  const frame = page.locator('[data-window="files"]');
  await expect(frame).toBeVisible({ timeout: 15_000 });
  const box = () => frame.evaluate((el) => {
    const { x, y, width, height } = el.getBoundingClientRect();
    return { x, y, width, height };
  });
  await frame.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
  const first = await box();
  await page.mouse.move(first.x + 120, first.y + 20);
  await page.mouse.down();
  await page.mouse.move(first.x + 200, first.y + 48, { steps: 6 });
  await expect(frame).toHaveAttribute("data-adjusting", "");
  await page.mouse.up();
  const moved = { ...first, x: first.x + 80, y: first.y + 28 };
  await expect.poll(box).toEqual(moved);
  await page.mouse.move(moved.x + moved.width - 2, moved.y + moved.height - 2);
  await page.mouse.down();
  await page.mouse.move(moved.x + moved.width - 82, moved.y + moved.height - 52, { steps: 5 });
  await page.mouse.up();
  const free = { ...moved, width: moved.width - 80, height: moved.height - 50 };
  await expect.poll(box).toEqual(free);
  await page.keyboard.press("Control+Alt+ArrowLeft");
  await expect(frame).toHaveAttribute("data-zone", "left");
  await page.keyboard.press("Control+Alt+ArrowDown");
  await expect(frame).toHaveAttribute("data-zone", "bottom-left");
  await page.keyboard.press("Control+Alt+ArrowDown");
  await expect.poll(box).toEqual(free);
  await page.keyboard.press("Control+Alt+w");
  await expect(frame).toHaveCount(0);
  await page.goto("/?open=files");
  await expect.poll(box).toEqual(free);
});
