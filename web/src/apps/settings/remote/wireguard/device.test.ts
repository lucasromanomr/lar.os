import { describe, expect, it } from "vitest";
import type { WireguardClientDto } from "@/api/generated/WireguardClientDto";
import type { WireguardStatusDto } from "@/api/generated/WireguardStatusDto";
import { deviceState, initialForm, isOnline, parsePort } from "./device";

const now = Date.parse("2026-12-11T12:00:00Z");
const device = (patch: Partial<WireguardClientDto> = {}): WireguardClientDto => ({
  id: 1, name: "phone", address: "10.14.0.2", enabled: true, createdAt: "2026-12-01T00:00:00Z",
  latestHandshake: null, endpoint: null, rxBytes: 2048, txBytes: 1024, ...patch,
});

describe("device state", () => {
  it("counts a handshake in the last 3 minutes as connected", () => {
    expect(isOnline(device({ latestHandshake: "2026-12-11T11:58:30Z" }), now)).toBe(true);
    expect(isOnline(device({ latestHandshake: "2026-12-11T11:50:00Z" }), now)).toBe(false);
    expect(isOnline(device({ latestHandshake: "2026-12-11T11:59:00Z", enabled: false }), now)).toBe(false);
  });

  it("says off, never, online with traffic, or last seen", () => {
    expect(deviceState(device({ enabled: false }), now, "en").key).toBe("settings.remote.wireguard.deviceOff");
    expect(deviceState(device(), now, "en").key).toBe("settings.remote.wireguard.never");
    const online = deviceState(device({ latestHandshake: "2026-12-11T11:59:00Z" }), now, "en");
    expect(online).toEqual({ key: "settings.remote.wireguard.online", vars: { rx: "2 KB", tx: "1 KB" } });
    const seen = deviceState(device({ latestHandshake: "2026-12-11T10:00:00Z" }), now, "en");
    expect(seen.key).toBe("settings.remote.wireguard.lastSeen");
    expect(seen.vars?.when).toBe("2 hours ago");
  });
});

describe("form", () => {
  const status: WireguardStatusDto = {
    toolsInstalled: true, server: null, running: false, clients: [], foreign: [],
    suggestedPort: 51822, suggestedSubnet: "10.14.0.0/24", lan: ["192.168.8.0/24"],
  };

  it("starts from the suggestions, then from what is saved", () => {
    expect(initialForm(status)).toMatchObject({ enabled: true, port: 51822, subnet: "10.14.0.0/24", routeAll: false });
    const saved = { ...status, server: {
      enabled: false, endpoint: "home.example.com", port: 51830, subnet: "10.20.0.0/24", address: "10.20.0.1",
      routeAll: true, dns: "", publicKey: "k",
    } };
    expect(initialForm(saved)).toEqual({ enabled: false, endpoint: "home.example.com", port: 51830, subnet: "10.20.0.0/24", routeAll: true, dns: "" });
  });

  it("takes only high whole ports", () => {
    expect(parsePort(" 51822 ")).toBe(51822);
    expect(parsePort("80")).toBeNull();
    expect(parsePort("70000")).toBeNull();
    expect(parsePort("5182.5")).toBeNull();
    expect(parsePort("")).toBeNull();
  });
});
