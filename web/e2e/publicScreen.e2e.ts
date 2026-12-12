import { expect, type Locator, test } from "@playwright/test";
import { mockFirstRunApi } from "./firstRunApi";

const viewport = { width: 568, height: 320 };
const insets = { top: 8, right: 36, bottom: 16, left: 44 };

test.use({ viewport, isMobile: true, hasTouch: true, reducedMotion: "reduce" });

test.beforeEach(async ({ page }) => {
  await page.addInitScript((safeArea) => {
    document.addEventListener("DOMContentLoaded", () => {
      for (const [edge, inset] of Object.entries(safeArea)) {
        document.documentElement.style.setProperty(`--safe-${edge}`, `${inset}px`);
      }
    });
  }, insets);
});

async function expectSafeBounds(locator: Locator) {
  await expect(locator).toBeInViewport({ ratio: 1 });
  const bounds = await locator.boundingBox();
  if (!bounds) throw new Error("Expected a visible element");
  expect(bounds.x).toBeGreaterThanOrEqual(insets.left);
  expect(bounds.x + bounds.width).toBeLessThanOrEqual(viewport.width - insets.right);
  expect(bounds.y).toBeGreaterThanOrEqual(insets.top);
  expect(bounds.y + bounds.height).toBeLessThanOrEqual(viewport.height - insets.bottom);
}

test("keeps a protected share within the landscape safe area", async ({ page }) => {
  const token = "landscape-share-token";
  await page.route(`**/api/public/share/${token}`, (route) => route.fulfill({
    json: { locked: true, expiresAt: null, item: null },
  }));
  await page.goto(`/s/${token}`);

  const title = page.getByRole("heading", { name: "Protected link" });
  await expect(title).toBeVisible();
  await expectSafeBounds(page.locator("main > section").filter({ has: title }));
  await page.keyboard.press("Tab");
  const password = page.getByLabel("Password");
  await expect(password).toBeFocused();
  await password.fill("example-password");
  await page.keyboard.press("Tab");
  const open = page.getByRole("button", { name: "Open" });
  await expect(open).toBeFocused();
  await expectSafeBounds(open);
});

test("keeps first-run actions reachable in short landscape viewports", async ({ page }) => {
  await mockFirstRunApi(page);
  await page.goto("/");
  await expectSafeBounds(page.getByRole("heading", { name: "Create your account" }));
  await page.getByLabel("Username").fill("lar-owner");
  await page.getByLabel("Password", { exact: true }).fill("LarOS-Test-123!");
  await page.getByLabel("Confirm password").fill("LarOS-Test-123!");

  const create = page.getByRole("button", { name: "Create account" });
  await create.scrollIntoViewIfNeeded();
  await expectSafeBounds(create);
  await create.click();

  const welcome = page.getByRole("region", { name: "Welcome to LarOS" });
  await expectSafeBounds(welcome.getByRole("heading"));
  const skip = welcome.getByRole("button", { name: "Skip" });
  await skip.scrollIntoViewIfNeeded();
  await expectSafeBounds(skip);
  await skip.click();
  await expect(page.getByRole("heading", { name: "Name your server" })).toBeVisible();
});

test("keeps startup retry and sign-in actions reachable in landscape", async ({ page }) => {
  const status = "**/api/v1/auth/status";
  await page.route(status, (route) => route.fulfill({ json: { setupRequired: false, user: null } }));
  await page.route(status, (route) => route.fulfill({ status: 503 }), { times: 1 });
  await page.goto("/");

  const retry = page.getByRole("button", { name: "Try again" });
  await expectSafeBounds(retry);
  await retry.click();
  await expectSafeBounds(page.getByRole("heading", { name: "Welcome back" }));
  const signIn = page.getByRole("button", { name: "Sign in", exact: true });
  await signIn.scrollIntoViewIfNeeded();
  await expectSafeBounds(signIn);
});
