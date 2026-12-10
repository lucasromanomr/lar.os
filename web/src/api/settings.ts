// Settings API: thin wrappers over `/api/v1/settings` (see docs/features/settings.md).
import { request } from "./client";
import type { SettingsDto } from "./generated/SettingsDto";
import type { SettingsPatchDto } from "./generated/SettingsPatchDto";

export type { SettingsDto as Settings } from "./generated/SettingsDto";
export type { SettingsPatchDto as SettingsPatch } from "./generated/SettingsPatchDto";

export const settingsApi = {
  get: () => request<SettingsDto>("GET", "/v1/settings"),
  /** Only the fields sent change; answers with every setting. */
  patch: (patch: SettingsPatchDto) => request<SettingsDto>("PATCH", "/v1/settings", patch),
};
