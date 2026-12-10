import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";
import pkg from "./package.json" with { type: "json" };

export default defineConfig({
  plugins: [react()],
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
  },
});
