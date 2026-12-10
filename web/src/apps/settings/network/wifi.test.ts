import { describe, expect, it } from "vitest";
import type { NetworkInterfaceDto } from "@/api/generated/NetworkInterfaceDto";
import type { WifiNetworkDto } from "@/api/generated/WifiNetworkDto";
import { canJoin, needsPassword, signalBars, sortNetworks, ssidValid, wifiIsOnlyRoute, wifiPasswordProblem } from "./wifi";

const net = (ssid: string, over: Partial<WifiNetworkDto> = {}): WifiNetworkDto => ({
  ssid, signalPercent: 50, security: "wpaPersonal", frequencyMhz: 2437, band: "2.4GHz", known: false, inUse: false, ...over,
});

const iface = (name: string, kind: NetworkInterfaceDto["kind"], over: Partial<NetworkInterfaceDto> = {}): NetworkInterfaceDto => ({
  name, kind, state: "connected", mac: null, ipv4: [], ipv6: [], gateway: "192.168.1.1", connection: name, isPrimary: false, ...over,
});

describe("wifi rules", () => {
  it("maps signal to bars", () => {
    expect([0, 24, 25, 44, 45, 66, 67, 100].map(signalBars)).toEqual([0, 0, 1, 1, 2, 2, 3, 3]);
  });

  it("sorts in use, then known, then by signal and name", () => {
    const list = [net("b", { signalPercent: 90 }), net("a", { signalPercent: 90 }), net("k", { known: true, signalPercent: 10 }), net("u", { inUse: true, signalPercent: 5 })];
    expect(sortNetworks(list).map((n) => n.ssid)).toEqual(["u", "k", "a", "b"]);
  });

  it("refuses WEP, enterprise and mangled names", () => {
    expect(canJoin(net("ok"))).toBe(true);
    expect(canJoin(net("x", { security: "wep" }))).toBe(false);
    expect(canJoin(net("x", { security: "enterprise" }))).toBe(false);
    expect(canJoin(net("bad�name"))).toBe(false);
  });

  it("asks a password only for new secured networks", () => {
    expect(needsPassword(net("a"))).toBe(true);
    expect(needsPassword(net("a", { known: true }))).toBe(false);
    expect(needsPassword(net("a", { security: "open" }))).toBe(false);
  });

  it("checks passphrases and raw keys", () => {
    expect(wifiPasswordProblem("short")).toBe("length");
    expect(wifiPasswordProblem("a".repeat(64))).toBe(null);
    expect(wifiPasswordProblem("g".repeat(64))).toBe("length");
    expect(wifiPasswordProblem("good password")).toBe(null);
    expect(wifiPasswordProblem("senhação123")).toBe("characters");
  });

  it("counts SSID bytes", () => {
    expect(ssidValid("")).toBe(false);
    expect(ssidValid("a".repeat(32))).toBe(true);
    expect(ssidValid("ç".repeat(17))).toBe(false);
  });

  it("detects Wi-Fi as the only route out", () => {
    expect(wifiIsOnlyRoute([iface("wlan0", "wifi"), iface("eth0", "ethernet", { state: "disconnected" })])).toBe(true);
    expect(wifiIsOnlyRoute([iface("wlan0", "wifi"), iface("eth0", "ethernet")])).toBe(false);
    expect(wifiIsOnlyRoute([iface("eth0", "ethernet")])).toBe(false);
  });
});
