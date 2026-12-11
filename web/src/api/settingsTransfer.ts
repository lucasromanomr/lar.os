// Settings transfer (`/api/v1/settings-transfer`): the settings as a password-protected file.
import { api, request } from "./client";
import type { ExportedSettingsDto } from "./generated/ExportedSettingsDto";
import type { ExportSettingsDto } from "./generated/ExportSettingsDto";
import type { ImportedSettingsDto } from "./generated/ImportedSettingsDto";
import type { ImportSettingsDto } from "./generated/ImportSettingsDto";

/** Typed calls of the settings transfer. Files travel as base64. */
export const settingsTransferApi = {
  export: (password: string) =>
    request<ExportedSettingsDto>("POST", "/v1/settings-transfer/export", { password } satisfies ExportSettingsDto),
  /** Replaces the settings; the server restarts a moment later. */
  import: (file: string, password: string) =>
    request<ImportedSettingsDto>("POST", "/v1/settings-transfer/import", { file, password } satisfies ImportSettingsDto),
  /** Whether the server answers right now, for waiting through its restart. */
  reachable: () => api.authStatus().then(() => true, () => false),
};
