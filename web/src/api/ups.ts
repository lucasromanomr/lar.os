// UPS (`/api/v1/ups`): the battery seen through NUT and what happens when the power fails.
import { request } from "./client";
import type { UpsDto } from "./generated/UpsDto";
import type { UpsSettingsDto } from "./generated/UpsSettingsDto";

export const upsApi = {
  get: () => request<UpsDto>("GET", "/v1/ups"),
  saveSettings: (body: UpsSettingsDto) => request<UpsSettingsDto>("PUT", "/v1/ups/settings", body),
  /** Installs NUT when needed and sets it up for the UPS on USB; can take minutes. */
  setUp: () => request<UpsDto>("POST", "/v1/ups/setup"),
};
