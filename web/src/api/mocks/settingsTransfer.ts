// Mock of `/api/v1/settings-transfer`: exports a small file, refuses a wrong password.
import type { ImportSettingsDto } from "../generated/ImportSettingsDto";
import { failure, json, type MockRoute } from "./respond";

/** The password the mock's file opens with. */
export const MOCK_TRANSFER_PASSWORD = "senha-forte";

/** Answers settings transfer requests. */
export const settingsTransferMock: MockRoute = (method, url, body) => {
  if (method !== "POST") return undefined;
  if (url.pathname === "/api/v1/settings-transfer/export") {
    const { password } = body as { password: string };
    if (password.length < 8) return json(400, { error: "too short", code: "settings_transfer_password_short", params: { min: "8" } });
    return json(200, { file: btoa("LAROS-SETTINGS1\nmock") });
  }
  if (url.pathname !== "/api/v1/settings-transfer/import") return undefined;
  const wanted = body as ImportSettingsDto;
  if (wanted.password !== MOCK_TRANSFER_PASSWORD) return failure(400, "settings_transfer_wrong_password", "wrong");
  return json(202, { tables: 24 });
};
