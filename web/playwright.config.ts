import { env } from "node:process";
import { defineConfig } from "@playwright/test";

const origin = "http://127.0.0.1:4173";

export default defineConfig({
  testDir: "./e2e",
  testMatch: "**/*.e2e.ts",
  forbidOnly: Boolean(env.CI),
  reporter: [["list"], ["html", { open: "never" }]],
  use: {
    baseURL: origin,
    browserName: "chromium",
    launchOptions: { executablePath: env.PLAYWRIGHT_CHROMIUM_EXECUTABLE },
    locale: "en-US",
    serviceWorkers: "block",
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
  },
  webServer: {
    command: "npm run preview -- --host 127.0.0.1 --port 4173 --strictPort --bypass-lock",
    gracefulShutdown: { signal: "SIGTERM", timeout: 5000 },
    url: origin,
  },
});
