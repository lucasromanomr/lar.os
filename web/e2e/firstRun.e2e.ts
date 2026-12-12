import { expect, type Locator, type Page, test } from "@playwright/test";
import { mockFirstRunApi } from "./firstRunApi";

const owner = { username: "lar-owner", password: "LarOS-Test-123!" };

async function createOwner(page: Page, hasTouch = false) {
  const username = page.getByLabel("Username", { exact: true });
  const password = page.getByLabel("Password", { exact: true });
  const confirmation = page.getByLabel("Confirm password", { exact: true });

  if (hasTouch) {
    await expect(username).not.toBeFocused();
    await page.keyboard.press("Tab");
  }
  await expect(username).toBeFocused();
  await username.fill(owner.username);
  await page.keyboard.press("Tab");
  await expect(password).toBeFocused();
  await password.fill(owner.password);
  await page.keyboard.press("Tab");
  await expect(confirmation).toBeFocused();
  await confirmation.fill(owner.password);
  await page.keyboard.press("Enter");
}

async function expectControlsFit(page: Page, ...controls: Locator[]) {
  const viewport = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    width: document.documentElement.clientWidth,
    height: window.innerHeight,
  }));
  expect(viewport.scrollWidth).toBeLessThanOrEqual(viewport.width);
  for (const control of controls) {
    await expect(control).toBeInViewport({ ratio: 1 });
    const bounds = await control.boundingBox();
    if (!bounds) throw new Error("Expected a visible control");
    expect(bounds.x).toBeGreaterThanOrEqual(0);
    expect(bounds.x + bounds.width).toBeLessThanOrEqual(viewport.width);
    expect(bounds.y).toBeGreaterThanOrEqual(0);
    expect(bounds.y + bounds.height).toBeLessThanOrEqual(viewport.height);
  }
}

for (const { width, height } of [{ width: 390, height: 844 }, { width: 820, height: 1180 }, { width: 1440, height: 900 }]) {
  test.describe(`${width}px first run`, () => {
    test.use({ viewport: { width, height }, isMobile: width === 390, hasTouch: width < 1000 });

    test("creates the owner by keyboard and keeps the wizard controls in view", async ({ page }) => {
      const requests = await mockFirstRunApi(page);
      await page.goto("/");
      const accountTitle = page.getByRole("heading", { name: "Create your account" });
      await expect(accountTitle).toBeVisible();
      await expectControlsFit(page, accountTitle, page.getByLabel("Confirm password"), page.getByRole("button", { name: "Create account" }));
      await createOwner(page, width < 1000);

      const welcome = page.getByRole("region", { name: "Welcome to LarOS" });
      await expect(welcome).toBeVisible();
      expect(requests.credentials).toEqual([owner]);
      await expectControlsFit(page, welcome.getByRole("button", { name: "Português (Brasil)" }), welcome.getByRole("button", { name: "Skip" }));
      for (const title of ["Name your server", "Pick a look", "LarOS is ready"]) {
        await page.getByRole("button", { name: "Skip" }).click();
        await expect(page.getByRole("heading", { name: title, exact: true })).toBeVisible();
      }
      const done = page.getByRole("region", { name: "LarOS is ready" });
      const learn = done.getByRole("button", { name: "Explore tutorials" });
      await expectControlsFit(page, learn, done.getByRole("button", { name: "Recover from backup" }), done.getByRole("button", { name: "Start using LarOS" }));
      await learn.click();
      await expect(page.getByRole("heading", { name: "Help and tutorials" })).toBeVisible();
    });
  });
}

test("selects Portuguese and resumes setup on reload", async ({ page }) => {
  const requests = await mockFirstRunApi(page);
  await page.goto("/");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await createOwner(page);
  await expect(page.getByRole("button", { name: "English" })).toHaveAttribute("aria-current", "true");
  await page.getByRole("button", { name: "Português (Brasil)" }).click();
  const serverTitle = page.getByRole("heading", { name: "Dê um nome ao servidor" });
  await expect(serverTitle).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "pt-BR");
  expect(requests.settingsChanges).toEqual([{ language: "pt-BR" }]);

  await page.reload();
  await expect(serverTitle).toBeVisible();
  await expect(page.getByLabel("Nome do servidor")).toHaveValue("LarOS");
});

test("retries a failed selected language asset without blanking the page", async ({ page }) => {
  const requests = await mockFirstRunApi(page);
  await page.addInitScript(() => localStorage.setItem("lar.language", "pt-BR"));
  const catalogAsset = /\/assets\/pt-BR-[^/]+\.js$/;
  const errors: Error[] = [];
  page.on("pageerror", (error) => errors.push(error));
  await page.route(catalogAsset, (route) => route.fulfill({ status: 503 }), { times: 1 });
  const failedAsset = page.waitForResponse(catalogAsset);
  await page.goto("/");
  expect((await failedAsset).status()).toBe(503);

  await expect(page.getByText("Não foi possível iniciar o LarOS. Tente carregá-lo de novo.")).toBeVisible();
  expect(requests.authChecks).toBe(0);
  const retry = page.getByRole("button", { name: "Tentar de novo" });
  await page.keyboard.press("Tab");
  await expect(retry).toBeFocused();
  const retriedAsset = page.waitForResponse(catalogAsset);
  await page.keyboard.press("Enter");
  expect((await retriedAsset).status()).toBe(200);
  await expect(page.getByRole("heading", { name: "Crie sua conta" })).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "pt-BR");
  expect(errors).toEqual([]);
});
