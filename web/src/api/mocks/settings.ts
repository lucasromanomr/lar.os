// Mock of `/api/v1/settings`: kept in memory for the visit.
import type { SettingsDto } from "../generated/SettingsDto";
import type { SettingsPatchDto } from "../generated/SettingsPatchDto";
import { json, type MockRoute } from "./respond";

let settings: SettingsDto = {
  name: "LarOS",
  language: "pt-BR",
  theme: "auto",
  accent: "blue",
  wallpaper: { kind: "builtin", id: "default" },
  timezone: "America/Sao_Paulo",
  updateChannel: "stable",
  autoInstallUpdates: false,
  reduceTransparency: false,
  dockMagnification: true,
};

/** Answers GET and PATCH on the settings record, and the wallpaper upload (the image itself stays in the page). */
export const settingsMock: MockRoute = (method, url, body) => {
  if (url.pathname === "/api/v1/settings/wallpaper" && method === "PUT") {
    settings = { ...settings, wallpaper: { kind: "custom" } };
    return json(200, settings);
  }
  if (url.pathname !== "/api/v1/settings") return undefined;
  if (method === "PATCH") settings = { ...settings, ...(body as SettingsPatchDto) };
  return json(200, settings);
};

/** The mock's current settings, for other mocks that depend on them (updates). */
export function getMockSettings(): SettingsDto {
  return settings;
}
