// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import type { SettingsDto } from "@/api/generated/SettingsDto";
import { getAppearance } from "@/design";
import { appearanceFromSettings, getServerSettings, loadServerSettings, patchServerSettings, resetServerSettings } from "./serverSettings";

const SETTINGS: SettingsDto = {
  name: "Casa", language: "en", theme: "dark", accent: "green", wallpaper: { kind: "builtin", id: "default" },
  timezone: "UTC", updateChannel: "stable", reduceTransparency: true, dockMagnification: false,
};

function reply(status: number, body: unknown) {
  return Promise.resolve(new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } }));
}

afterEach(() => resetServerSettings());

describe("appearanceFromSettings", () => {
  it("keeps only the appearance fields", () => {
    expect(appearanceFromSettings(SETTINGS)).toEqual({ theme: "dark", accent: "green", reduceTransparency: true, dockMagnification: false });
  });
});

describe("server settings store", () => {
  it("loads once and applies the appearance and the page title", async () => {
    let calls = 0;
    setTransport(() => {
      calls += 1;
      return reply(200, SETTINGS);
    });
    await Promise.all([loadServerSettings(), loadServerSettings()]);
    expect(calls).toBe(1);
    expect(getServerSettings()?.name).toBe("Casa");
    expect(getAppearance().accent).toBe("green");
    expect(document.title).toBe("Casa");
  });

  it("rolls a refused change back", async () => {
    setTransport(() => reply(200, SETTINGS));
    await loadServerSettings();
    setTransport(() => reply(400, { error: "bad name", code: "invalid" }));
    await expect(patchServerSettings({ name: "" })).rejects.toMatchObject({ code: "invalid" });
    expect(getServerSettings()?.name).toBe("Casa");
  });

  it("keeps the server's answer after a change", async () => {
    setTransport(() => reply(200, SETTINGS));
    await loadServerSettings();
    setTransport(() => reply(200, { ...SETTINGS, accent: "pink" }));
    await patchServerSettings({ accent: "pink" });
    expect(getAppearance().accent).toBe("pink");
  });
});
