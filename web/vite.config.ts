import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { normalizePath, type Plugin } from "vite";
import { defineConfig } from "vitest/config";
import pkg from "./package.json" with { type: "json" };

/** Emits `sw.js` with a build id, so every build is a new service worker (see sw/sw.js). */
function pwaServiceWorker(): Plugin {
  return {
    name: "laros-service-worker",
    apply: "build",
    generateBundle() {
      const build = `${pkg.version}-${Date.now().toString(36)}`;
      const source = readFileSync(new URL("./sw/sw.js", import.meta.url), "utf8").replaceAll("__BUILD__", build);
      this.emitFile({ type: "asset", fileName: "sw.js", source });
    },
  };
}

/** Fills Portuguese's English fallbacks without loading both catalogs in production. */
function catalogFallbacks(): Plugin {
  const english = fileURLToPath(new URL("./src/i18n/en.json", import.meta.url));
  const portuguese = normalizePath(fileURLToPath(new URL("./src/i18n/pt-BR.json", import.meta.url)));
  return {
    name: "laros-catalog-fallbacks",
    apply: "build",
    enforce: "pre",
    transform(source, id) {
      if (id !== portuguese) return;
      this.addWatchFile(english);
      return JSON.stringify({ ...JSON.parse(readFileSync(english, "utf8")), ...JSON.parse(source) });
    },
  };
}

export default defineConfig({
  plugins: [react(), catalogFallbacks(), pwaServiceWorker()],
  resolve: {
    alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) },
  },
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
  },
  css: {
    modules: { localsConvention: "camelCaseOnly" },
  },
  server: {
    proxy: {
      // Host stays the dev server's, matching the page's Origin (the terminal WebSocket checks it).
      "/api": { target: "http://localhost:3000", changeOrigin: false, ws: true },
    },
  },
  test: {
    environment: "node",
    setupFiles: ["src/test/setup.ts"],
    coverage: {
      provider: "v8",
      include: ["src/**/*.{ts,tsx}"],
      // The fake backend for `VITE_MOCK=1` (api/mock*) is a development aid, not product code.
      exclude: ["src/**/*.test.{ts,tsx}", "src/test/**", "src/api/generated/**", "src/api/mock*.ts", "src/api/mocks/**", "src/**/*.d.ts", "src/main.tsx"],
      reporter: ["text-summary", "html", "lcov", "json-summary"],
      reportsDirectory: "coverage",
      // Floor a few points under the measured numbers (docs/testing.md): `npm run check` fails
      // when coverage drops. Raise it when coverage grows; never lower it to make a change pass.
      thresholds: { lines: 55, statements: 54, branches: 48, functions: 45 },
    },
  },
});
