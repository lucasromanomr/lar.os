// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import type { SettingsDto } from "@/api/generated/SettingsDto";
import { getAppearance } from "@/design";
import { appearanceFromSettings, getServerSettings, loadServerSettings, patchServerSettings, resetServerSettings } from "./serverSettings";

const SETTINGS: SettingsDto = {
  name: "Casa", language: "en", theme: "dark", accent: "green", wallpaper: { kind: "builtin", id: "default" },
  timezone: "UTC", updateChannel: "stable", autoInstallUpdates: false, reduceTransparency: true, dockMagnification: false,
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

  it("sends changes one at a time and keeps a newer change over an older answer", async () => {
    setTransport(() => reply(200, SETTINGS));
    await loadServerSettings();
    const answers: Array<(response: Promise<Response>) => void> = [];
    setTransport(() => new Promise<Response>((resolve) => answers.push((response) => void response.then(resolve))));
    const theme = patchServerSettings({ theme: "light" });
    const accent = patchServerSettings({ accent: "pink" });
    await vi.waitFor(() => expect(answers).toHaveLength(1));
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(answers).toHaveLength(1); // the second waits for the first
    answers[0]?.(reply(200, { ...SETTINGS, theme: "light" }));
    await theme;
    expect(getAppearance()).toMatchObject({ theme: "light", accent: "pink" });
    await vi.waitFor(() => expect(answers).toHaveLength(2));
    answers[1]?.(reply(200, { ...SETTINGS, theme: "light", accent: "pink" }));
    await accent;
    expect(getServerSettings()).toMatchObject({ theme: "light", accent: "pink" });
  });

  it("takes back only the refused change", async () => {
    setTransport(() => reply(200, SETTINGS));
    await loadServerSettings();
    const answers: Array<(response: Promise<Response>) => void> = [];
    setTransport(() => new Promise<Response>((resolve) => answers.push((response) => void response.then(resolve))));
    const theme = patchServerSettings({ theme: "light" });
    const accent = patchServerSettings({ accent: "pink" });
    await vi.waitFor(() => expect(answers).toHaveLength(1));
    answers[0]?.(reply(400, { error: "no", code: "invalid" }));
    await expect(theme).rejects.toMatchObject({ code: "invalid" });
    expect(getAppearance()).toMatchObject({ theme: "dark", accent: "pink" });
    await vi.waitFor(() => expect(answers).toHaveLength(2));
    answers[1]?.(reply(200, { ...SETTINGS, accent: "pink" }));
    await accent;
    expect(getServerSettings()).toMatchObject({ theme: "dark", accent: "pink" });
  });
});
