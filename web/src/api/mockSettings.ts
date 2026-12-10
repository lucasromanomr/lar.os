// `VITE_MOCK=1` stand-in for `GET` and `PATCH /api/v1/settings`, kept in memory.
import type { SettingsDto } from "./generated/SettingsDto";

let settings: SettingsDto = {
  name: "lar",
  language: "en",
  theme: "auto",
  accent: "blue",
  wallpaper: { kind: "builtin", id: "dunes" },
  timezone: "UTC",
  updateChannel: "stable",
  reduceTransparency: false,
  dockMagnification: true,
};

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

/** The mock trusts the patch; the server checks every field. */
export function mockSettings(method: string, body: unknown): Response {
  if (method === "PATCH") settings = { ...settings, ...(body as Partial<SettingsDto>) };
  return json(200, settings);
}
