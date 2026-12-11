// Mock of `/api/v1/ups`: an APC on mains, fully charged.
import type { UpsDto } from "../generated/UpsDto";
import type { UpsSettingsDto } from "../generated/UpsSettingsDto";
import { json, type MockRoute } from "./respond";

let ups: UpsDto = {
  nut: "ready",
  ups: { name: "lar", model: "APC Back-UPS ES 700G", onBattery: false, lowBattery: false, charging: false, charge: 100, runtimeSeconds: 1860, load: 14 },
  settings: { shutdown: true, shutdownAt: 30 },
};

/** Answers UPS requests. */
export const upsMock: MockRoute = (method, url, body) => {
  if (url.pathname === "/api/v1/ups" && method === "GET") return json(200, ups);
  if (url.pathname === "/api/v1/ups/settings" && method === "PUT") {
    ups = { ...ups, settings: body as UpsSettingsDto };
    return json(200, ups.settings);
  }
  if (url.pathname === "/api/v1/ups/setup" && method === "POST") return json(200, ups);
  return undefined;
};
