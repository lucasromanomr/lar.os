// Server-wide preferences (`/api/v1/settings`): one record shared by every device.
import { request } from "./client";
import type { SettingsDto } from "./generated/SettingsDto";
import type { SettingsPatchDto } from "./generated/SettingsPatchDto";

/** Typed calls of the settings feature. */
export const settingsApi = {
  /** Every setting, with defaults filled in by the server. */
  get: () => request<SettingsDto>("GET", "/v1/settings"),
  /** Changes only the fields sent; answers with the full result. */
  patch: (change: SettingsPatchDto) => request<SettingsDto>("PATCH", "/v1/settings", change),
  /** Uploads a JPEG, PNG or WebP (up to 20 MB) and selects it as the wallpaper. */
  uploadWallpaper: (image: Blob) => request<SettingsDto>("PUT", "/v1/settings/wallpaper", image),
};

/** Where the uploaded wallpaper is served; the version makes the browser fetch a new upload. */
export function customWallpaperUrl(version: number): string {
  return `/api/v1/settings/wallpaper?v=${version}`;
}
